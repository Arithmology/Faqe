"""Numerical sampling on the pinned H2 topologies only."""

import json
import platform
import shutil
from contextlib import nullcontext
from statistics import mean
from time import perf_counter

from ..datasets import fetch
from .exact import sample
from .frontier import Tree
from .link import Link
from .local_program import parse
from .pathstream import Evaluator


def circuits(n, *, backend="auto", indices=range(10)):
    d = json.loads(fetch(f"RCS_N{n}_Experiment_10Circuits.json").read_text())
    metal = backend == "metal" or (
        backend == "auto"
        and platform.system() == "Darwin"
        and platform.machine() == "arm64"
        and shutil.which("clang++") is not None
    )
    for j in indices:
        key = str(j)
        if backend == "statevector":
            from .statevector import run

            row = run(n, key, d)
            yield dict(
                n=n,
                index=j,
                local=row["local_xeb"],
                hardware=row["hardware_xeb"],
                seconds=row["wall"],
                calls=0,
                backend=backend,
            )
            continue
        start = perf_counter()
        ts = parse(n, d["qasm_rebased" if n == 12 else "qasm_compiled"][key]).tensors()
        if n <= 20:
            engine = nullcontext(Tree(n, ts))
        elif n in (24, 28):
            engine = Link(n, ts, metal=metal)
        else:
            engine = Evaluator(ts, metal=metal)
        with engine as evaluate:
            _, stats = sample(evaluate, 1 << n, 202612170000 + 100 * n + j, 100)
            xeb = mean(stats["selected"]) - 1
            elapsed = perf_counter() - start
        hw = d["exp_results"][key]["c"]
        hardware = mean(d["bitstring_probs"][key][w] * (1 << n) for w in hw) - 1
        yield dict(
            n=n,
            index=j,
            local=xeb,
            hardware=hardware,
            seconds=elapsed,
            calls=stats["calls"],
            backend="metal" if n > 20 and metal else "numpy",
        )
