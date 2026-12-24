"""Paired release audit. See docs/migration.md for scope and replay commands."""

import argparse
import gzip
import json
import platform
from pathlib import Path
from statistics import mean
from typing import get_args
from unittest.mock import patch

import numpy as np
from performance import capture, check_walk, measure, paired, previous

import faqe
from faqe import chemistry, knapsack, spin
from faqe.benchmarks import DiscoveryTask
from faqe.circuits import exact
from faqe.datasets import fetch


def arrays(task, cases, old, new, tolerance=0.0):
    def run(solver):
        for args in cases:
            solver(*args)

    delta = 0.0
    for args in cases:
        a, b = old(*args), new(*args)
        assert a.shape == b.shape
        np.testing.assert_allclose(a, b, atol=tolerance, rtol=0)
        delta = max(delta, float(np.max(np.abs(a.astype(float) - b))))
    return dict(task=task, calls=len(cases), max_delta=delta, **measure(run, old, new))


def archives(legacy):
    from previous_faqe import chemistry as old_chemistry
    from previous_faqe import knapsack as old_knapsack

    # Capture actual proposals, including the classical control and the QPU.
    packs, bonds = [], []

    def record(target, solver):
        def call(*args):
            target.append(args)
            return solver(*args)

        return call

    quality = {}
    with (
        patch.object(knapsack, "repair", record(packs, knapsack.repair)),
        patch.object(chemistry, "choose", record(bonds, chemistry.choose)),
    ):
        for task in ("knapsack", "spin", "nitrogen"):
            old = legacy.benchmark(task)
            new = faqe.benchmark(task)
            assert old["cases"] == new["cases"]
            assert old["hardware"] == new["hardware"]
            assert abs(old["local"] - new["local"]) < 1e-10
            quality[task] = [old, new]
    assert len(packs) == 132 and len(bonds) == 24
    times = np.array(
        sorted(float(t[:-1]) for t in json.loads(fetch("arb_ON_jobs.json").read_text()))
    )
    assert len(times) == 38
    results = [
        arrays("knapsack", packs, old_knapsack.repair, knapsack.repair),
        arrays("spin", [(32, times)], legacy.spin.simulation, spin.simulation, 1e-10),
        arrays("nitrogen", bonds, old_chemistry.choose, chemistry.choose),
    ]

    # Fixed Rust arrays and the native unboxed argument/output vectors.
    results[0]["candidate"]["buffer_bytes"] = 4608 + max(
        8 * (len(v) + len(b)) for _, v, _, b in packs
    )
    results[1]["candidate"]["buffer_bytes"] = 16 * len(times)
    results[2]["candidate"]["buffer_bytes"] = 550 * 16 + 16 * 8 + 160 * 2
    return quality, results


def circuits(directory):
    from previous_faqe.circuits import exact as before

    if directory.is_file():
        with gzip.open(directory) as f:
            records = json.load(f)
    else:
        records = []
        for file in directory.rglob("*.json.gz"):
            with gzip.open(file) as f:
                records.append(json.load(f))
    cases = {}
    for case in records:
        row = case["row"]
        key = row["n"], row["index"]
        assert key not in cases and case["size"] == 1 << key[0]
        assert (
            case["count"] == 100
            and case["seed"] == 202612170000 + 100 * key[0] + key[1]
        )
        assert len(case["inputs"]) == row["calls"]
        cases[key] = case
    assert set(cases) == {(n, i) for n in range(12, 33, 4) for i in range(10)}

    def replay(solver, case):
        stream = iter(case["inputs"])

        def score(word):
            expected, p = next(stream)
            assert word == expected
            return p

        result = solver(score, case["size"], case["seed"], case["count"])
        assert next(stream, None) is None
        return result

    def run(solver):
        for key in sorted(cases):
            replay(solver, cases[key])

    scratch = 0
    for case in cases.values():
        reference = replay(before.sample, case)
        out, stats = replay(exact.sample, case)
        assert (out, stats) == reference
        assert mean(stats["selected"]) - 1 == case["row"]["local"]
        scratch = max(scratch, 8 * stats["budget"])
    result = measure(run, before.sample, exact.sample)
    # The Rust deck owns this storage outside the Python allocator.
    result["candidate"]["buffer_bytes"] = scratch
    return dict(
        task="rcs",
        calls=len(cases),
        max_delta=0,
        requests=sum(len(c["inputs"]) for c in cases.values()),
        local=mean(c["row"]["local"] for c in cases.values()),
        hardware=mean(c["row"]["hardware"] for c in cases.values()),
        **result,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("baseline", type=Path)
    parser.add_argument("--scores", type=Path, required=True)
    parser.add_argument("--scores-only", action="store_true")
    args = parser.parse_args()
    base = previous(args.baseline.resolve())
    report = dict(cpu=platform.machine(), system=platform.system(), solvers=[])
    if not args.scores_only:
        for name in get_args(DiscoveryTask):
            report["solvers"].append(paired(name, capture(name), base.discovery))
        report["walk"] = check_walk(base.discovery)
        assert report["walk"]["changed"] == 0
        report["quality"], results = archives(base)
        report["solvers"].extend(results)
    report["solvers"].append(circuits(args.scores))
    report["scores"] = args.scores.name
    regressions = []
    for row in report["solvers"]:
        new = row["candidate"]
        if row["task"] == "backtracking":
            new["buffer_bytes"] = 512 * 8
        new["accounted_bytes"] = new["peak_bytes"] + new.get("buffer_bytes", 0)
        old = row["baseline"]
        if new["accounted_bytes"] > old["peak_bytes"]:
            regressions.append(f"{row['task']} working memory")
        if new["cpu_ms"] > old["cpu_ms"]:
            regressions.append(f"{row['task']} median CPU time")
    report["regressions"] = regressions
    print(json.dumps(report, indent=2, allow_nan=False))
    if regressions:
        raise SystemExit("Regression against 0.2.3 in " + ", ".join(regressions))
