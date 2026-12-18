"""Recompute scores without using the hardware answers in any proposal."""

import csv
import gzip
import json
import shutil
import subprocess
import tempfile
from pathlib import Path
from statistics import mean
from time import perf_counter
from typing import Literal, get_args

import numpy as np

from . import spin
from .circuits.archive import circuits
from .datasets import DATA, fetch, lattice
from .knapsack import inputs, knapsack, metrics
from .native import executable
from .optimization import cuts, maxcut
from .reference import exact_cut


def _maxcut(native):
    rows = []
    for group, prefix in enumerate(("40", "144", "er", "105")):
        for i in range(10):
            with gzip.open(DATA / "maxcut" / f"{prefix}-{i}.json.gz") as f:
                d = json.load(f)
            n, edges = d["n"], d["edges"]

            def scale(score):
                return float((score - d["low"]) / (d["high"] - d["low"]))

            local = mean(
                scale(
                    maxcut(
                        n,
                        edges,
                        2026121702 + 10000 * group + 100 * i + r,
                        4096,
                        native=native,
                    )["best"]
                )
                for r in range(5)
            )
            exact = scale(exact_cut(n, edges)[0])
            bits = np.array([list(s[::-1]) for s in d["counts"]], np.uint8)[
                :, d["mapping"]
            ]
            hw = scale(cuts(bits, edges).max())
            rows.append((local, hw, exact))
    return _scores(rows, "fraction_of_cut_range", "elimination")


def _knapsack(native):
    rows = []
    for i, f in enumerate(sorted((DATA / "knapsack").glob("*.dat"))):
        v, w, b, opt = inputs(f)

        def run(method):
            return mean(
                knapsack(
                    v, w, b, 20261217 + 10 * i + r, 1000, method=method, native=native
                )["best"]
                / opt
                for r in range(5)
            )

        local = run("parity")
        random = run("random")
        counts = json.loads(f.with_name(f.stem + "_dat.json").read_text())[
            "raw_bitstring_counts"
        ]
        x = np.repeat(
            np.array([list(s[: len(v)]) for s in counts], dtype=np.uint8),
            list(counts.values()),
            axis=0,
        )
        hw = metrics(x, v, w, b)["best"] / opt
        rows.append((local, hw, 1.0, random))
    return dict(
        **_scores(
            rows, "fraction_of_optimum", "published optimum, verified by MILP in tests"
        ),
        random_repaired=mean(r[3] for r in rows),
    )


def _rust_records():
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        (work / "compact").mkdir()
        (work / "results").mkdir()
        program = executable("mis")
        for i in range(1, 46):
            shutil.copyfile(lattice(i), work / f"compact/{i}.bin")
        subprocess.run([program], check=True, cwd=work)
        with (work / "results/mis.csv").open() as f:
            for row in csv.DictReader(f):
                yield tuple(
                    int(row[k]) for k in ("opt", "cpu_fixed", "hw_fixed", "greedy")
                )


def _independent(native):
    from .lattice import records

    rows = (
        _rust_records() if native else (row for i in range(1, 46) for row in records(i))
    )
    totals = np.zeros(3)
    count = 0
    for best, local, hw, greedy in rows:
        totals += np.array([local, hw, greedy]) / best
        count += 1
    if count != 582563:
        raise ArithmeticError("Array count mismatch")
    local, hw, greedy = (totals / count).tolist()
    return dict(
        cases=count,
        metric="fraction_of_optimum",
        local=local,
        hardware=hw,
        reference=1.0,
        reference_method="column DP",
        greedy=greedy,
    )


def _spin():
    data = {
        float(t[:-1]): v
        for t, v in json.loads(fetch("arb_ON_jobs.json").read_text()).items()
    }
    times = np.array(sorted(data))
    ref = spin.exact(32, times)
    local = spin.simulation(32, times)
    hardware = [mean(1 - s.count("1") / 16 for s in data[t]) for t in times]
    return _scores(
        list(zip(abs(local - ref), abs(hardware - ref), np.zeros(len(ref)))),
        "magnetization_mae",
        "momentum sum",
    )


def _nitrogen():
    from .chemistry import nitrogen

    ref = np.loadtxt(fetch("energies_n2_6-31g.txt"), skiprows=1)
    hw = np.loadtxt(fetch("sqd_energies_d-4M.txt"))
    if not np.allclose(ref[:, 0], hw[:, 0]):
        raise ArithmeticError("Mismatched bond lengths")
    local = np.array(
        [
            nitrogen(float(r), fetch(f"R_16_{r:.2f}_fcidump.txt"))["energy_hartree"]
            for r in ref[:, 0]
        ]
    )
    fci = ref[:, -1]
    hf = ref[:, 1]
    result = _scores(
        list(
            zip(abs(local - fci) * 1000, abs(hw[:, 1] - fci) * 1000, np.zeros(len(ref)))
        ),
        "mae_millihartree",
        "archived FCI",
    )
    result["correlation_recovered"] = {
        k: float(np.mean((hf - e) / (hf - fci)))
        for k, e in (("local", local), ("hardware", hw[:, 1]))
    }
    return result


def _scores(rows, metric, method):
    local, hw, ref = (float(mean(x[i] for x in rows)) for i in range(3))
    return dict(
        cases=len(rows),
        metric=metric,
        local=local,
        hardware=hw,
        reference=ref,
        reference_method=method,
    )


def _rcs(width, backend):
    cases = [
        row
        for n in ([width] if width else range(12, 33, 4))
        for row in circuits(n, backend=backend)
    ]
    return dict(
        cases=len(cases),
        metric="linear_xeb",
        local=mean(r["local"] for r in cases),
        hardware=mean(r["hardware"] for r in cases),
        calls=sum(r["calls"] for r in cases),
        circuits=cases,
    )


DiscoveryTask = Literal[
    "backtracking",
    "polynomial_learning",
    "simon",
    "amplitude_estimation",
    "group_testing",
]
Task = Literal[
    "maxcut",
    "independent_set",
    "knapsack",
    "spin",
    "nitrogen",
    "rcs",
    DiscoveryTask,
]
TASKS = get_args(Task)


def benchmark(
    task: Task | Literal["discovery"],
    *,
    width: int | None = None,
    backend: Literal["auto", "numpy", "metal", "statevector"] = "auto",
) -> dict[str, object]:
    """Run a benchmark. Inspect evidence and scope before comparing scores. May download pinned data and compile local kernels."""
    if task not in (*TASKS, "discovery") or backend not in (
        "auto",
        "numpy",
        "metal",
        "statevector",
    ):
        raise ValueError("Invalid benchmark or backend")
    if task != "rcs" and (width is not None or backend != "auto"):
        raise ValueError("Width and backend apply only to rcs")
    if width is not None and (type(width) is not int or width not in range(12, 33, 4)):
        raise ValueError("Expected 12, 16, 20, 24, 28 or 32 qubits")
    start = perf_counter()
    if task == "discovery":
        results = [benchmark(name) for name in get_args(DiscoveryTask)]
        return dict(
            task=task,
            mode="suite",
            results=results,
            elapsed_seconds=perf_counter() - start,
        )
    native = shutil.which("rustc") is not None
    run = {
        "maxcut": lambda: _maxcut(native),
        "independent_set": lambda: _independent(native),
        "knapsack": lambda: _knapsack(native),
        "spin": _spin,
        "nitrogen": _nitrogen,
        "rcs": lambda: _rcs(width, backend),
    }
    if task in run:
        result = dict(mode="archive", **run[task]())
    else:
        from .discovery_benchmarks import compare

        result = compare(task)
    return dict(task=task, **result, elapsed_seconds=perf_counter() - start)
