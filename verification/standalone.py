"""Run only with the pinned 0.2.4 wheel installed. No imports from the candidate."""

import argparse
import asyncio
import gzip
import json
import math
import os
import platform
import random
import statistics
import subprocess
import sys
import tempfile
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from importlib.metadata import version
from pathlib import Path
from struct import unpack_from

import numpy as np

import faqe
from faqe.benchmarks import TASKS
from faqe.circuits.exact import sample
from faqe.datasets import fetch, lattice
from faqe.knapsack import inputs
from faqe.lattice import _sites, optimum
from faqe.native import executable
from faqe.optimization import cuts

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/release/faqe"


def rcs():
    """Both executables receive identical callback values on each host."""
    path = ROOT / f"verification/rcs-{platform.machine()}.json.gz"
    with gzip.open(path) as f:
        traces = json.load(f)
    rows = []
    for case in traces:
        stream = iter(case["inputs"])

        def score(word):
            expected, p = next(stream)
            assert word == expected
            return p

        words, stats = sample(score, case["size"], case["seed"], case["count"])
        assert next(stream, None) is None
        row = dict(case["row"], words=list(words), selected=list(stats["selected"]))
        row["local"] = statistics.mean(row["selected"]) - 1
        assert row["local"] == case["row"]["local"]
        rows.append(row)
    return dict(
        cases=len(rows),
        calls=sum(r["calls"] for r in rows),
        local=statistics.mean(r["local"] for r in rows),
        hardware=statistics.mean(r["hardware"] for r in rows),
        circuits=rows,
    )


def prepare(task):
    if task == "independent_set":

        def load(i):
            for attempt in range(3):
                try:
                    return lattice(i)
                except OSError:
                    if attempt == 2:
                        raise
                    time.sleep(attempt + 1)

        with ThreadPoolExecutor(4) as pool:
            list(pool.map(load, range(1, 46)))
    elif task == "nitrogen":
        for name in ["energies_n2_6-31g.txt", "sqd_energies_d-4M.txt"] + [
            f"R_16_{i / 10:.2f}_fcidump.txt" for i in range(7, 31)
        ]:
            fetch(name)
    elif task == "spin":
        fetch("arb_ON_jobs.json")
    elif task in ("amplitude_estimation", "simon"):
        faqe.benchmark(task)


def process(cmd):
    # On Linux wait4 includes the Python parent's resident pages inherited
    # before exec. GNU time spawns the measured command from a small process
    # and reports that child's peak instead. Keep wait4's precise CPU times.
    with tempfile.TemporaryFile() as output, tempfile.NamedTemporaryFile() as rss:
        if sys.platform == "linux":
            cmd = ["/usr/bin/time", "-o", rss.name, "-f", "%M", "--", *cmd]
        start = time.perf_counter()
        pid = os.posix_spawn(
            str(cmd[0]),
            list(map(str, cmd)),
            os.environ,
            file_actions=[(os.POSIX_SPAWN_DUP2, output.fileno(), 1)],
        )
        _, status, usage = os.wait4(pid, 0)
        elapsed = time.perf_counter() - start
        assert status == 0, (cmd, status)
        peak = int(rss.read()) * 1024 if sys.platform == "linux" else usage.ru_maxrss
        assert peak > 0, (cmd, peak)
        output.seek(0)
        out = json.load(output)
    return out, dict(
        wall=elapsed,
        cpu=usage.ru_utime + usage.ru_stime,
        peak_rss=peak,
    )


def check(old, new, tolerance=1e-10):
    if isinstance(old, dict):
        for k, v in old.items():
            assert k in new, k
            check(v, new[k], tolerance)
    elif isinstance(old, (tuple, list)):
        for a, b in zip(old, new, strict=True):
            check(a, b, tolerance)
    elif isinstance(old, float):
        assert math.isfinite(new) and abs(old - new) <= tolerance, (old, new)
    else:
        assert old == new, (old, new)


def quality(task, old, new):
    assert old["cases"] == new["cases"]
    check(old["hardware"], new["hardware"])
    if task == "nitrogen":
        # PySCF targets 1e-9 Eh. Require the Rust mean absolute error to
        # stay within that numerical tolerance AND never exceed the baseline.
        assert new["local"] <= old["local"] + 1e-10
        assert abs(new["local"] - old["local"]) <= 1e-6
    else:
        check(old["local"], new["local"])
    for key in [
        "random_repaired",
        "greedy",
        "reference",
        "diagnostics",
        "calls",
        "shots",
        "evidence",
    ]:
        if key in old:
            check(old[key], new[key])
    for key in ["controls", "initial_control"]:
        if key in old:
            check(
                {
                    k: v
                    for k, v in old[key].items()
                    if k not in ["scope", "reference_method"]
                    and not k.endswith("seconds")
                },
                new[key],
            )
    if task == "rcs":
        assert new["cases"] == 60 and new["calls"] == 48497
        for a, b in zip(old["circuits"], new["circuits"], strict=True):
            for key in ("n", "index", "words", "selected", "calls", "hardware"):
                assert a[key] == b[key], key
    if task == "simon":
        for a, b in zip(old["runs"], new["runs"], strict=True):
            check(a["local"], b["local"])
            check(a["hardware"], b["hardware"])


def measure(task, pairs):
    prepare(task)
    cmds = dict(
        python=[sys.executable, "-m", "faqe", "benchmark", task],
        rust=[BINARY, "benchmark", task],
    )
    if task == "rcs":
        cmds["python"] = [sys.executable, Path(__file__), "--reference-rcs"]
        cmds["rust"] = [BINARY.parent / "examples/rcs-audit", "replay"]
    if task == "fresh":
        cmds = dict(
            python=[sys.executable, "-m", "faqe", "example", "nitrogen"],
            rust=[BINARY, "example", "nitrogen"],
        )
    rng = random.Random(8227)
    samples = []
    outputs = {}
    for _ in range(pairs):
        row = {}
        for name in rng.sample(list(cmds), 2):
            outputs[name], row[name] = process(cmds[name])
        a, b = outputs["python"], outputs["rust"]
        if task == "fresh":
            assert -110 < b["energy_hartree"] <= a["energy_hartree"] + 1e-9
        else:
            quality(task, a, b)
        samples.append(row)
        print(task, len(samples), row, file=sys.stderr, flush=True)
    summary = {}
    for key in ["cpu", "wall", "peak_rss"]:
        summary[key] = {
            name: statistics.median(r[name][key] for r in samples) for name in cmds
        }
    field = "energy_hartree" if task == "fresh" else "local"
    return dict(
        task=task,
        results={k: v[field] for k, v in outputs.items()},
        cases=a.get("cases", 1),
        summary=summary,
        pairs=samples,
        regressions=[k for k, v in summary.items() if v["rust"] > v["python"]],
    )


def search(req):
    """Best cut after the local search in the 0.2.4 engine, which its API never exposed."""
    n, shots = req["n"], req["shots"]
    lines = [f"{n} {len(req['edges'])}"]
    lines += [f"{u} {v} {w}" for u, v, w in req["edges"]]
    lines += [f"parity {req['seed']} {shots} 1"]
    out = subprocess.run(
        [executable("baseline")],
        input="\n".join(lines).encode(),
        stdout=subprocess.PIPE,
        check=True,
    ).stdout
    size = (shots + 63) // 64 * n * 8
    x = []
    for _ in range(2):
        # A timing line precedes the raw samples and again their refined copies.
        out = out.split(b"\n", 1)[1]
        words = np.frombuffer(out[:size], np.uint8).reshape(-1, n, 8)
        bits = np.unpackbits(words, bitorder="little", axis=2).transpose(0, 2, 1)
        x.append(bits.reshape(-1, n)[:shots])
        out = out[size:]
    x = np.concatenate(x)
    scores = cuts(x, req["edges"])
    # The first maximum, so a raw sample wins a tie.
    i = int(scores.argmax())
    return dict(best=float(scores[i]), answer=x[i].tolist())


def audit():
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from performance import capture
    from proof import CHECKS, VALUES
    from proof import check as prove

    from faqe import chemistry

    def compare(req, new):
        """An answer may differ from 0.2.4 only if it is better, and its claim must hold."""
        old = faqe.solve(req)
        if new.get("best", 0) > old.get("best", 0):
            del old["best"], old["answer"]
        if old.get("status") == "unknown":
            del old["status"], old["assignment"]
        check(old, new)
        # Too few samples settle nothing, and some problems are out of reach.
        claim = (
            req["task"] in CHECKS
            and new.get("proof", True) is not None
            and new.get("period", 0) is not None
            and new.get("complete", True)
        )
        if claim:
            prove(req, new)
        return claim

    async def verify():
        params = StdioServerParameters(command=str(BINARY), args=["mcp"])
        async with stdio_client(params) as (r, w), ClientSession(r, w) as c:
            await c.initialize()
            assert {t.name for t in (await c.list_tools()).tools} == {
                "catalog",
                "example",
                "solve",
                "judge",
                "benchmark",
            }
            catalog = (await c.call_tool("catalog", {})).structuredContent
            check(faqe.catalog(), catalog)
            for name, req in catalog["examples"].items():
                result = await c.call_tool("solve", {"request": req})
                assert not result.isError, (name, result.content)
                if name != "nitrogen":
                    claim = compare(req, result.structuredContent)
                    assert claim == (name != "rcs")
                else:
                    assert -110 < result.structuredContent["energy_hartree"] < -108
            invalid = await c.call_tool(
                "solve", {"request": dict(task="maxcut", n=True, edges=[])}
            )
            assert invalid.isError
            for name in VALUES:
                case = dict(request=catalog["examples"][name], claim=dict(value=1))
                prove(case, (await c.call_tool("judge", case)).structuredContent)
                case["claim"] = {}
                assert (await c.call_tool("judge", case)).isError
            bench = await c.call_tool("benchmark", {"task": "backtracking"})
            assert bench.structuredContent["hardware"] is None
            sample_result = await c.call_tool("example", {"task": "rcs"})
            check(faqe.example("rcs"), sample_result.structuredContent)

    asyncio.run(verify())

    def native(*args):
        return json.loads(subprocess.check_output([BINARY, *args]))

    assert len(native("example")) == 11
    # Fixed bond data isolates selected CI from the choice of fresh orbitals.
    energy = native("benchmark", "nitrogen")["energies"]
    delta = []
    for i, x in enumerate(energy, 7):
        bond = i / 10
        y = chemistry.nitrogen(bond, fetch(f"R_16_{bond:.2f}_fcidump.txt"))[
            "energy_hartree"
        ]
        check(y, x, 1e-9)
        delta.append(abs(y - x))
    print("Maximum energy difference", max(delta), flush=True)

    # Reuse a single native server for differential tests on API inputs.
    with subprocess.Popen(
        [BINARY, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
    ) as server:

        def tool(name, **arguments):
            call = dict(
                jsonrpc="2.0",
                id=2,
                method="tools/call",
                params=dict(name=name, arguments=arguments),
            )
            print(json.dumps(call), file=server.stdin, flush=True)
            result = json.loads(server.stdout.readline())["result"]
            assert not result["isError"], result
            return result["structuredContent"]

        def solve(req):
            return tool("solve", request=req)

        verdicts = Counter()

        def judge(req, out):
            """Judge the answer of 0.2.4 and a value above every answer."""
            old = faqe.solve(req)
            for claim in (
                dict(value=old["best"], answer=old["answer"]),
                dict(value=out["best"] + 1),
            ):
                ruling = tool("judge", request=req, claim=claim)
                for part in ("best", "answer", "proof"):
                    assert ruling[part] == out[part]
                ahead = claim["value"] - out["best"]
                if ahead < -1e-9:
                    verdict = "beaten"
                elif out["proof"] is None:
                    verdict = "open"
                else:
                    verdict = "impossible" if ahead > 1e-9 else "best_possible"
                assert ruling["verdict"] == verdict
                if verdict != "open":
                    prove(dict(request=req, claim=claim), ruling)
                verdicts[verdict] += 1

        def refined(req, out):
            """Without a proof the refined samples decide. A proof may only improve them."""
            old = search(req)
            if out["proof"] is None or old["best"] >= out["best"] - 1e-9:
                check(old, out)
            return old

        try:
            import inspect

            from faqe import discovery

            for name in TASKS[6:]:
                fn = getattr(discovery, name)
                cases = capture(name)
                proven = 0
                for args in cases:
                    req = dict(
                        task=name, **dict(inspect.signature(fn).bind(*args).arguments)
                    )
                    req = json.loads(json.dumps(req, default=lambda v: v.tolist()))
                    if name == "simon" and req["shots"] > 4096:
                        # The archive uses 8200 draws. The public API caps a
                        # request at 4096. Check full batches in quality().
                        req["shots"] = 4096
                    proven += compare(req, solve(req))
                print(name, len(cases), "checked,", proven, "proven", flush=True)
            rng = random.Random(741)
            for n in range(2, 12):
                edges = [
                    [i, j] for i in range(n) for j in range(i) if rng.random() < 0.5
                ]
                req = dict(
                    task="maxcut",
                    n=n,
                    edges=[[*e, rng.choice([0, 1, -1, 2, -3])] for e in edges],
                    shots=131,
                    seed=n,
                )
                raw = solve(dict(req, refine=False))
                check(faqe.solve(req), raw)
                assert raw["proof"] is None
                out = solve(req)
                prove(req, out)
                refined(req, out)
                judge(req, out)
                req = dict(task="independent_set", n=n, edges=edges, seed=n)
                out = solve(req)
                assert compare(req, out)
                judge(req, out)
            # Raw samples of dense signed graphs leave the most to refine.
            dense = random.Random(8227)
            for n in (30, 60, 90):
                edges = [
                    [i, j, dense.choice([1, -1, 2, -3])]
                    for i in range(n)
                    for j in range(i)
                    if dense.random() < 0.5
                ]
                req = dict(task="maxcut", n=n, edges=edges, shots=131, seed=n)
                raw = solve(dict(req, refine=False))
                check(faqe.solve(req), raw)
                out = solve(req)
                refined(req, out)
                assert out["best"] > raw["best"]
                # The smallest of these graphs is within reach of a proof.
                assert (out["proof"] is None) == (n > 30)
                judge(req, out)
            best = dict(raw=0, refined=0, proven=0)
            for g, group in enumerate(["40", "144", "er", "105"]):
                for i in range(10):
                    path = ROOT / f"src/faqe/data/maxcut/{group}-{i}.json.gz"
                    graph = json.loads(gzip.decompress(path.read_bytes()))
                    for r in range(5):
                        # The benchmark's seeds and shots.
                        req = dict(
                            task="maxcut",
                            n=graph["n"],
                            edges=graph["edges"],
                            shots=4096,
                            seed=2026121702 + 10000 * g + 100 * i + r,
                        )
                        out = solve(req)
                        # All runs share the graph's proof, so check it once.
                        if r == 0:
                            proof = out["proof"]
                            prove(req, out)
                            check(out["best"], graph["high"], 1e-9)
                            judge(req, out)
                        assert out["proof"] == proof
                        old = refined(req, out)
                        raw = solve(dict(req, refine=False))
                        for name, v in dict(raw=raw, refined=old, proven=out).items():
                            best[name] += v["best"] >= graph["high"] - 1e-9
            print("maxcut runs at the published maximum, of 200:", best, flush=True)
            assert best["proven"] == 200
            for path in sorted((ROOT / "src/faqe/data/knapsack").glob("*.dat")):
                *data, largest = inputs(path)
                values, weights, capacity = (x.tolist() for x in data)
                req = dict(
                    task="knapsack", values=values, weights=weights, capacity=capacity
                )
                out = solve(req)
                assert compare(req, out) and out["best"] == largest, path
                judge(req, out)
            arrays = 0
            for i in range(1, 46):
                archive = lattice(i).read_bytes()
                for j in dense.sample(range(len(archive) // 72), 20):
                    columns = unpack_from("<18H", archive, 72 * j)
                    sites, edges = _sites(columns)
                    if sites:
                        req = dict(task="independent_set", n=len(sites), seed=j)
                        req["edges"] = [[u, v] for u, v, _ in edges]
                        out = solve(req)
                        assert compare(req, out) and out["best"] == optimum(columns)
                        arrays += 1
            print(
                "knapsack optima proven: 12. Array optima proven:", arrays, flush=True
            )
            print("claims judged:", dict(verdicts), flush=True)
            assert len(verdicts) == 4
            for _ in range(60):
                # At long times 0.2.4 itself is off by more than the usual tolerance.
                n, top = 2 * dense.randrange(1, 129), 10 ** dense.randrange(7)
                times = [dense.uniform(0, top) for _ in range(20)]
                req = dict(task="spin", n=n, times=times)
                prove(req, solve(req))
                k = 2 ** dense.randrange(1, 7)
                req = dict(
                    task="amplitude_estimation",
                    amplitudes=[dense.gauss(0, 1) for _ in range(k)],
                    good=dense.sample(range(k), dense.randrange(k + 1)),
                    bits=dense.randrange(1, 13),
                )
                assert compare(req, solve(req))
            print("spin and amplitude error bounds hold in 60 cases each", flush=True)
            for family in ["clique", "cycle", "pairs"]:
                for n in (4, 8, 12, 128):
                    req = dict(task="rcs", family=family, n=n, shots=20, seed=10)
                    check(faqe.solve(req), solve(req))
            for i in range(100):
                n = rng.randrange(2, 7)
                gates = []
                for _ in range(rng.randrange(20)):
                    q, b = rng.sample(range(n), 2)
                    if rng.random() < 0.3:
                        gates.append(dict(q=q, other=b, d=[1, rng.randint(0, 2)]))
                    else:
                        gates.append(dict(q=q, a=[1, 0], b=[1, rng.randint(0, 2)]))
                req = dict(
                    task="rcs",
                    n=n,
                    gates=gates,
                    shots=10,
                    seed=i,
                    cells=rng.choice([0, 5, 65536]),
                )
                assert faqe.solve(req)["counts"] == solve(req)["counts"]
        finally:
            server.stdin.close()


if __name__ == "__main__":
    assert version("faqe") == "0.2.4"
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference-rcs", action="store_true")
    parser.add_argument("--audit", action="store_true")
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--out", type=Path, default=Path("standalone.json"))
    parser.add_argument("tasks", nargs="*")
    args = parser.parse_args()
    if args.reference_rcs:
        print(json.dumps(rcs()))
    elif args.audit:
        audit()
    else:
        report = dict(system=platform.system(), machine=platform.machine(), tasks=[])
        for task in args.tasks or [*TASKS, "fresh"]:
            report["tasks"].append(measure(task, args.pairs))
            args.out.write_text(json.dumps(report, indent=2, allow_nan=False))
        failures = [
            (r["task"], r["regressions"]) for r in report["tasks"] if r["regressions"]
        ]
        if failures:
            raise SystemExit(f"Regressions against 0.2.4 {failures}")
