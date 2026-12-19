"""Measure identical discovery solver calls against a trusted, unpacked earlier wheel."""

import importlib.util
import json
import random
import sys
import tracemalloc
from pathlib import Path
from statistics import median
from time import perf_counter_ns, thread_time_ns
from typing import get_args
from unittest.mock import patch

import numpy as np

import faqe
from faqe import discovery
from faqe.benchmarks import DiscoveryTask


def previous(folder):
    spec = importlib.util.spec_from_file_location(
        "previous_faqe", folder / "faqe" / "__init__.py"
    )
    package = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = package
    spec.loader.exec_module(package)
    return package


def capture(task):
    """Reuse the actual benchmark generators without timing downloads or scoring."""
    solver = getattr(discovery, task)
    cases = []

    def record(*args):
        cases.append(args)
        return solver(*args)

    with patch.object(discovery, task, record):
        faqe.benchmark(task)
    assert cases
    return cases


def paired(task, cases, legacy):
    old, new = getattr(legacy, task), getattr(discovery, task)

    def run(solver):
        for args in cases:
            solver(*args)

    # Check individual outputs before measuring. Do not retain output history.
    max_error = 0.0
    distinct_witnesses = 0
    for args in cases:
        a, b = old(*args), new(*args)
        if task == "backtracking":
            x, y = a.pop("assignment"), b.pop("assignment")
            for z in (x, y):
                if z is not None:
                    assert all(
                        any(bool(z & (1 << (abs(j) - 1))) == (j > 0) for j in c)
                        for c in args[1]
                    )
            left, right = a.pop("branches"), b.pop("branches")
            if x != y:
                assert x is not None and y is not None
                distinct_witnesses += 1
                split = ((x ^ y) & -(x ^ y)).bit_length() - 1
                assert abs(left[split][0] - left[split][1]) < 1e-12
                left, right = left[: split + 1], right[: split + 1]
            for u, v in zip(left, right, strict=True):
                max_error = max(max_error, abs(u[0] - v[0]), abs(u[1] - v[1]))
            max_error = max(
                max_error,
                abs(a.pop("zero_phase_probability") - b.pop("zero_phase_probability")),
            )
        if task == "amplitude_estimation":
            for key in ["values", "probabilities", "estimate"]:
                delta = np.abs(np.asarray(a.pop(key)) - np.asarray(b.pop(key)))
                max_error = max(max_error, float(np.max(delta, initial=0)))
        assert a == b, (task, a, b)
    assert max_error < 1e-10
    return dict(
        task=task,
        calls=len(cases),
        changed_witnesses=distinct_witnesses,
        max_delta=max_error,
        **measure(run, old, new),
    )


def measure(run, old, new):
    repeats = 1
    while True:
        t = thread_time_ns()
        for _ in range(repeats):
            run(old)
            run(new)
        if thread_time_ns() - t >= 5_000_000:
            break
        repeats *= 2
    times = {old: [], new: []}
    rng = random.Random(8227)
    for _ in range(7):
        for solver in rng.sample([old, new], 2):
            start = perf_counter_ns()
            cpu = thread_time_ns()
            for _ in range(repeats):
                run(solver)
            times[solver].append(
                (
                    (perf_counter_ns() - start) / repeats,
                    (thread_time_ns() - cpu) / repeats,
                )
            )

    def metrics(solver):
        tracemalloc.start()
        try:
            run(solver)
            peak = tracemalloc.get_traced_memory()[1]
        finally:
            tracemalloc.stop()
        wall, cpu = zip(*times[solver], strict=True)
        return dict(
            median_ms=median(wall) / 1e6,
            cpu_ms=median(cpu) / 1e6,
            peak_bytes=peak,
            wall_ms=[round(t / 1e6, 6) for t in wall],
            cpu_samples_ms=[round(t / 1e6, 6) for t in cpu],
        )

    return dict(baseline=metrics(old), candidate=metrics(new))


def check_walk(legacy):
    """Distinguish a changed, valid witness from a changed decision at a tie."""
    rng = random.Random(741)
    changed = lost = gained = 0
    worst = 0.0
    for _ in range(250):
        n = rng.randrange(1, 10)
        clauses = [
            [j * rng.choice([-1, 1]) for j in rng.sample(range(1, n + 1), min(n, 3))]
            for _ in range(rng.randrange(0, n * 6))
        ]
        bits = rng.randrange(1, 10)
        a, b = [mod.backtracking(n, clauses, bits) for mod in (legacy, discovery)]
        worst = max(
            worst, abs(a["zero_phase_probability"] - b["zero_phase_probability"])
        )
        assert a["nodes"] == b["nodes"]
        for result in (a, b):
            witness = result["assignment"]
            if witness is not None:
                assert all(
                    any(bool(witness & (1 << (abs(j) - 1))) == (j > 0) for j in c)
                    for c in clauses
                )
        if a["assignment"] != b["assignment"]:
            changed += 1
            lost += b["assignment"] is None
            gained += a["assignment"] is None
            for u, v in zip(a["branches"], b["branches"]):
                if (u[1] > u[0]) != (v[1] - v[0] > 1e-12):
                    assert abs(u[1] - u[0]) < 2e-12
                    break
            else:
                raise AssertionError("Witness changed without a tied decision")
    assert worst < 1e-10
    return dict(cases=250, max_delta=worst, changed=changed, lost=lost, gained=gained)


if __name__ == "__main__":
    legacy = previous(Path(sys.argv[1]).resolve())
    results = [
        paired(name, capture(name), legacy.discovery)
        for name in get_args(DiscoveryTask)
    ]
    # Both replays use a populated archive cache. Include parsing, generation,
    # classical controls and scoring. Shell startup is outside both timers.
    suite = measure(lambda package: package.benchmark("discovery"), legacy, faqe)
    print(
        json.dumps(
            dict(
                solvers=results, suite=suite, walk_stress=check_walk(legacy.discovery)
            ),
            indent=2,
        )
    )
