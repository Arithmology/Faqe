"""Fresh Rust contraction against independent H2 probabilities and Python."""

import argparse
import gzip
import json
import math
import os
import platform
import random
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/release/examples/rcs-audit"
TRACES = ROOT / f"verification/rcs-{platform.machine()}.json.gz"


def source(n):
    from faqe.datasets import fetch

    return json.loads(fetch(f"RCS_N{n}_Experiment_10Circuits.json").read_text())


def reference(n, i):
    # The original x86 capture used two different OpenBLAS kernels. Pin
    # their order when supported, before importing NumPy. Never force
    # AVX-512 instructions on a runner which does not implement them.
    native = True
    if n <= 16 and sys.platform == "linux" and platform.machine() == "x86_64":
        if 1 <= i <= 3:
            os.environ["OPENBLAS_CORETYPE"] = "Haswell"
        elif "avx512f" in Path("/proc/cpuinfo").read_text():
            os.environ["OPENBLAS_CORETYPE"] = "SkylakeX"
        else:
            native = False
    from faqe.circuits import archive

    original = archive.sample
    inputs = []
    draws = []

    def observe(score, *args):
        def evaluate(word):
            weight = float(score(word))
            inputs.append((word, weight))
            return weight

        words, stats = original(evaluate, *args)
        draws.extend(words)
        return words, stats

    archive.sample = observe
    (row,) = archive.circuits(n, indices=[i])
    print(json.dumps(dict(row=row, inputs=inputs, words=draws, native_order=native)))


def measure(n, i, paired, baseline=None):
    from standalone import process

    cmds = {"rust": [BINARY, n, i]}
    if baseline:
        cmds["baseline"] = [baseline, n, i]
    elif paired:
        cmds["python"] = [sys.executable, Path(__file__), "--reference", n, i]
    order = random.Random(8227 + 10 * n + i).sample(list(cmds), len(cmds))
    results = {name: process(cmds[name]) for name in order}
    run, metrics = results["rust"]
    run["metrics"] = metrics
    if baseline:
        prior, timing = results["baseline"]
        assert prior["row"]["words"] == run["row"]["words"]
        for (w, p), (v, q) in zip(prior["inputs"], run["inputs"], strict=True):
            assert w == v and abs(p - q) <= tolerance(n, p), (n, i, w, p, q)
        prior["metrics"] = timing
        run["reference"] = prior
    elif paired:
        prior, timing = results["python"]
        assert prior["row"]["calls"] == run["row"]["calls"]
        for (w, p), (v, q) in zip(prior["inputs"], run["inputs"], strict=True):
            assert w == v and abs(p - q) <= tolerance(n, p), (n, i, w, p, q)
        # Compare XEB on identical words even when this CPU cannot execute
        # the historical BLAS kernel. verify() always checks every historical
        # draw as well as running the Python sampler on the Rust weights.
        scores = dict(prior["inputs"])
        aligned = statistics.mean(scores[w] for w in run["row"]["words"]) - 1
        assert abs(aligned - run["row"]["local"]) <= tolerance(n, aligned + 1)
        if prior["native_order"]:
            assert prior["words"] == run["row"]["words"]
            assert abs(prior["row"]["local"] - aligned) <= 1e-10
        prior.update(metrics=timing, aligned_xeb=aligned)
        run["reference"] = prior
    return run


def compare(directory, width=None):
    # Ten independent process pairs per width, one for each benchmark circuit.
    for n in range(12, 33, 4):
        if width is not None and width != n:
            continue
        rows = [
            json.loads((directory / f"{n}-{i}.json").read_bytes()) for i in range(10)
        ]
        assert all(r["check"]["changed"] == 0 for r in rows)
        for key in ("wall", "cpu", "peak_rss"):
            old = statistics.median(r["reference"]["metrics"][key] for r in rows)
            new = statistics.median(r["metrics"][key] for r in rows)
            print(n, key, old, new, flush=True)
            assert new <= old, (n, key, old, new)


def tolerance(n, p):
    return 1e-10 if n <= 20 else 1e-5 + 5e-6 * abs(p)


def verify(t, run):
    from faqe.circuits.exact import sample

    n = t["row"]["n"]
    row = run["row"]
    assert row["n"] == n and row["index"] == t["row"]["index"]
    assert len(run["inputs"]) == row["calls"] == len(t["inputs"])
    assert len({w for w, _ in run["inputs"]}) == row["calls"]
    assert abs(t["row"]["hardware"] - row["hardware"]) < 1e-10
    errors = []
    for (w, p), (old, q) in zip(run["inputs"], t["inputs"], strict=True):
        assert w == old and math.isfinite(p) and p >= 0
        assert abs(p - q) <= tolerance(n, q), (n, row["index"], w, p, q)
        errors.append(abs(p - q))

    def draws(inputs):
        stream = iter(inputs)

        def value(word):
            expected, p = next(stream)
            assert word == expected
            return p

        w, stats = sample(value, t["size"], t["seed"], t["count"])
        assert next(stream, None) is None
        return list(w), list(stats["selected"])

    words, selected = draws(run["inputs"])
    assert words == row["words"] and selected == row["selected"]
    assert abs(row["local"] - (statistics.mean(selected) - 1)) < 1e-10
    prior, old_scores = draws(t["inputs"])
    assert abs(statistics.mean(old_scores) - 1 - t["row"]["local"]) < 1e-10
    changed = sum(x != y for x, y in zip(words, prior, strict=True))
    assert changed == 0, (n, row["index"], changed)
    return dict(max_error=max(errors), changed=changed, previous=t["row"]["local"])


def audit(i, directory, quick, paired, baseline=None):
    from standalone import process

    directory.mkdir(exist_ok=True, parents=True)
    with gzip.open(TRACES) as f:
        traces = {v["row"]["n"]: v for v in json.load(f) if v["row"]["index"] == i}
    for n in range(12, 33, 4):
        # A published word does not generally occur in the sampler's requests.
        data = source(n)
        probs = data["bitstring_probs"][str(i)]
        word = next(iter(probs))
        expected = probs[word] * (1 << n)
        # Also exercise CPU fallback on macOS, where auto prefers Metal.
        if platform.system() == "Darwin" and n >= 24:
            cpu, _ = process([BINARY, n, i, str(int(word, 2)), "cpu"])
            assert cpu["engine"] == "cpu"
            assert abs(cpu["inputs"][0][1] - expected) <= tolerance(n, expected)
        result, _ = process([BINARY, n, i, str(int(word, 2))])
        got = result["inputs"][0][1]
        assert abs(expected - got) <= max(1e-8, tolerance(n, expected)), (
            n,
            i,
            got,
            expected,
        )
        print(
            "Published probability", n, i, expected, got, result["engine"], flush=True
        )
        if quick and n > 20:
            continue
        run = measure(n, i, paired, baseline)
        run["control"] = {"word": word, "expected": expected, "actual": got}
        path = directory / f"{n}-{i}.json"
        path.write_text(json.dumps(run, allow_nan=False))
        run["check"] = verify(traces[n], run)
        if baseline:
            run["reference"]["check"] = verify(traces[n], run["reference"])
        print(n, i, run["check"], run["metrics"], flush=True)
        path.write_text(json.dumps(run, allow_nan=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference", nargs=2, type=int)
    parser.add_argument("--quick", action="store_true")
    pair = parser.add_mutually_exclusive_group()
    pair.add_argument("--paired", action="store_true")
    pair.add_argument("--rust-baseline", type=Path)
    parser.add_argument("--compare-32", action="store_true")
    parser.add_argument("--compare", action="store_true")
    parser.add_argument("--index", type=int, default=0)
    parser.add_argument("--out", type=Path, default=Path("fresh"))
    args = parser.parse_args()
    if args.reference:
        reference(*args.reference)
    elif args.compare or args.compare_32:
        compare(args.out, 32 if args.compare_32 else None)
    else:
        audit(args.index, args.out, args.quick, args.paired, args.rust_baseline)
