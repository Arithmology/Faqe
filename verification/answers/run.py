"""Reproduce the native application-answer comparison on the current wheel."""

import argparse
import ctypes as ct
import json
import math
import platform
import random
import subprocess
import sys
import tempfile
from decimal import Decimal
from pathlib import Path
from statistics import median
from time import perf_counter_ns

import numpy as np

from faqe import discovery_benchmarks as fixtures
from faqe.discovery_benchmarks import _anf, _collision, _satisfies, _sudoku


class Input(ct.Structure):
    _fields_ = [("data", ct.c_void_p), ("count", ct.c_uint), ("width", ct.c_uint)]


def puzzles(cases):
    for n, clauses, valid in cases:
        assert 1 <= n <= 9 and len(clauses) <= 32
        # Clause order inside a disjunction cannot affect its truth.
        # Grade against the original unmodified problem below.
        unique = dict.fromkeys(tuple(sorted(c)) for c in clauses)
        data = np.zeros((len(unique), 3), dtype=np.uint8)
        for i, c in enumerate(unique):
            assert len(c) <= 3 and all(0 < abs(x) <= n for x in c)
            data[i, : len(c)] = [x if x > 0 else 9 - x for x in c]
        solutions = {
            x
            for x in range(1 << n)
            if _satisfies(x, clauses) and (valid is None or valid(x))
        }
        yield data, n, solutions or {65535}


def polynomials(cases):
    for table, d in cases:
        assert len(table) == (1024 if d == 1 else 256) and 1 <= d <= 4
        terms = _anf(table, d)
        assert all(m.bit_count() <= d for m in terms)
        if d == 1:
            assert 0 not in terms
            answer = sum(terms)
        else:
            answer = tuple(
                sum(1 << (m % 64) for m in terms if m // 64 == j) for j in range(4)
            )
        yield np.asarray(table, dtype=np.uint8), d, answer


def periods(cases):
    for table, _, _ in cases:
        n = len(table).bit_length() - 1
        assert (
            2 <= n <= 12
            and len(table) == 1 << n
            and min(table) >= 0
            and max(table) < len(table)
        )
        yield np.array(table, dtype=np.uint32), n, _collision(table, 0, 0)


def states(cases):
    for vector, good, _ in cases:
        if len(vector) == 4:
            assert good == [2, 3] and vector[1] == vector[2] == 0
        else:
            assert len(vector) == 16 and good == list(range(1, 16, 2))
        weights = [Decimal.from_float(float(v)) ** 2 for v in vector]
        target = sum(weights[i] for i in good) / sum(weights)
        yield np.array(vector, dtype=np.float64), 0, float(target)


def pools(tables):
    for table in tables:
        n = len(table).bit_length() - 1
        mask = sum(1 << i for i in range(n) if table[1 << i])
        assert n in (3, 5, 7, 8) and len(table) == 1 << n
        assert all(v == int(bool(i & mask)) for i, v in enumerate(table))
        assert n == 8 or mask.bit_count() == 1
        yield np.array(table, dtype=np.uint8), n, mask


def workloads():
    # Consume the same generators as the simulation, without running any solvers.
    grids = (_sudoku(n)[0] for n in range(1, 10))
    yield (
        "sudoku",
        "witness",
        list(puzzles(grids)),
        ("word_sat", "scalar_sat", "wide_sat"),
    )
    yield (
        "cnf",
        "witness",
        list(puzzles((7, cs, None) for cs in fixtures._cnfs())),
        ("word_sat", "scalar_sat", "wide_sat"),
    )
    yield (
        "linear",
        "linear",
        list(polynomials(args for args, _ in fixtures._linear())),
        ("singletons", "gather"),
    )
    yield (
        "nonlinear",
        "nonlinear",
        list(polynomials(args for args, _ in fixtures._nonlinear())),
        ("packed_anf", "byte_anf"),
    )
    refs = ("find", "split", "direct_map")
    aria = ((fixtures._aria_table(n), 0, 0) for n in range(2, 13))
    yield "aria", "period", list(periods(aria)), refs
    yield (
        "relabeled",
        "period",
        list(periods(args for args, _ in fixtures._varied())),
        refs,
    )
    data = fixtures._forte_columns(inputs_only=True)
    circuits = dict.fromkeys(
        zip(data["circuit_name"].values(), data["circuit_width"].values(), strict=True)
    )
    forte = ((fixtures._forte_state(name, n), [2, 3], n - 2) for name, n in circuits)
    off_grid = ((x, list(range(1, 16, 2)), 5) for x in fixtures._off_grid())
    yield "forte", "probability", list(states(forte)), ("direct", "fma")
    yield "off_grid", "probability", list(states(off_grid)), ("direct", "fma")
    ref = ("singletons", "coded_pools", "early_singletons")
    yield "single", "group", list(pools(fixtures._pool(n, 1) for n in (3, 5, 7))), ref
    all_items = (fixtures._pool(n, 1 << i) for n in (3, 5, 7) for i in range(n))
    yield "all_positions", "group", list(pools(all_items)), ref
    unique = (fixtures._pool(8, m) for m in range(256) if m.bit_count() >= 2)
    yield "multiple", "multiple", list(pools(unique)), ("singletons",)


def stress():
    """Independent checks outside the tuned timing corpus."""
    rng = random.Random(920819)
    formulas = [(n, [[j] for j in range(1, n + 1)], None) for n in range(1, 10)]
    formulas.extend([(9, [[]], None), (9, [], None), (9, [[9], [-9]], None)])
    for i in range(160):
        n = 1 + i % 9
        clauses = [
            [rng.choice((-1, 1)) * rng.randint(1, n) for _ in range(rng.randint(1, 3))]
            for _ in range(rng.randint(1, 32))
        ]
        formulas.append((n, clauses, None))
    yield "witness", list(puzzles(formulas)), ("word_sat", "scalar_sat", "wide_sat")
    monomials = (
        ([int(x & m == m) for x in range(256)], max(2, m.bit_count()))
        for m in range(256)
        if m.bit_count() <= 4
    )
    yield "nonlinear", list(polynomials(monomials)), ("packed_anf", "byte_anf")

    def labeled():
        for n in range(2, 13):
            size = 1 << n
            for period in (
                range(size)
                if n <= 8
                else (0, 1, size // 2, size - 1, rng.randrange(size))
            ):
                perm = list(range(size))
                rng.shuffle(perm)
                yield [perm[min(x, x ^ period)] for x in range(size)], 0, 0

    yield "period", list(periods(labeled())), ("find", "split", "direct_map")
    yield (
        "multiple",
        list(pools([int(bool(x & m)) for x in range(256)] for m in range(256))),
        ("singletons",),
    )
    vectors = [([a, 0, 0, b], [2, 3], 0) for a, b in [(0, 1), (1, 0), (1, 1), (-1, 1)]]
    vectors.extend(
        ([rng.uniform(-1, 1) for _ in range(16)], list(range(1, 16, 2)), 0)
        for _ in range(128)
    )
    yield "probability", list(states(vectors)), ("direct", "fma")


def normalization_edges():
    """Exercise both sides of the short reciprocal's guard at many phases."""
    for offset in (-(2.0**-27), 0.0, 2.0**-27):
        radius = math.sqrt(1 + offset)
        for step in (0.0, radius, math.inf):
            r = math.nextafter(radius, step)
            for i in range(65):
                angle = i * math.pi / 64
                yield [r * math.cos(angle), 0, 0, r * math.sin(angle)], [2, 3], 0
    for exponent in (1, 2, 8, 24, 26, 27, 511, 512, 537):
        b = 2.0**-exponent
        a = math.sqrt(1 - b * b)
        for towards in (0.0, a, math.inf):
            yield [math.nextafter(a, towards), 0, 0, b], [2, 3], 0


def check(name, rows, observed):
    for (_, _, target), out in zip(rows, observed, strict=True):
        if name == "witness":
            assert int(out) in target
        elif name == "probability":
            assert math.isfinite(out) and abs(out - target) <= 2e-15
        elif name == "nonlinear":
            assert tuple(map(int, out)) == target
        else:
            assert int(out) == target, (name, int(out), target)


def prepare(lib, label, name, rows, refs, division_free=False):
    # The harness groups equivalent deterministic requests before timing.
    # No key or reference value is passed to the kernels.
    if label != "stress":
        unique = {}
        for x, n, target in rows:
            key = (x.tobytes(), n)
            if key in unique:
                assert unique[key][2] == target
            else:
                unique[key] = (x, n, target)
        rows = list(unique.values())
    assert rows and len(rows) <= 1024
    if name in {"group", "multiple"}:
        assert all((n == 8) == (name == "multiple") for _, n, _ in rows)
    methods = ("candidate", *refs)
    funcs = {}
    output = (
        np.empty((len(rows), 4), dtype=np.uint64)
        if name == "nonlinear"
        else np.empty(
            len(rows), dtype=np.float64 if name == "probability" else np.uint16
        )
    )
    for i, method in enumerate(methods):
        alternate = division_free and name == "probability" and i == 0
        kernel = getattr(lib, "probability_free" if alternate else name + str(i))
        kernel.argtypes = (ct.POINTER(Input), ct.c_uint, ct.c_uint, ct.c_void_p)
        kernel.restype = None
        funcs[method] = kernel
    return rows, funcs, output


def check_blocks(name, rows, kernel):
    """Check empty batches and every tail for blocks of two or three."""
    for size in range(6):
        # The first unrequested row has no storage.
        inputs = (Input * (size + 1))()
        answers = np.full(size + 1, 65535, dtype=np.uint16)
        prefix = [rows[j % len(rows)] for j in range(size)]
        for i, (x, n, _) in enumerate(prefix):
            inputs[i] = Input(x.ctypes.data, len(x), n)
        kernel(inputs, size, 1, answers.ctypes.data)
        check(name, prefix, answers[:size])
        assert (answers[size:] == 65535).all()


def check_probability_batches(lib):
    """Match fused division on extremes, mixed pairs, tails and empty batches."""
    vectors = []
    for length, left, right in (
        (4, 0, -537),
        (4, -511, -537),
        (16, -507, -508),
        (16, 510, 509),
        (4, 1, 0),
        (16, 0, -537),
        (16, -1, 1),
        (4, 0, -1),
    ):
        x = np.zeros(length, dtype=np.float64)
        x[0], x[-1] = 2.0**left, 2.0**right
        vectors.append(x)
    for count in range(len(vectors) + 1):
        inputs = (Input * (count + 1))()
        for i, x in enumerate(vectors[:count]):
            inputs[i] = Input(x.ctypes.data, len(x), 0)
        baseline = np.full(count + 1, -1.0)
        observed = baseline.copy()
        lib.probability0(inputs, count, 1, baseline.ctypes.data)
        lib.probability_free(inputs, count, 1, observed.ctypes.data)
        assert observed[-1] == -1.0 and observed.tobytes() == baseline.tobytes()


def race(lib, label, name, rows, refs, rounds, division_free=False):
    rows, funcs, output = prepare(lib, label, name, rows, refs, division_free)
    methods = tuple(funcs)
    rng = random.Random(74193)
    times = {m: [] for m in methods}
    errors = {}
    for r in range(rounds + 1):
        rng.shuffle(rows)
        inp = (Input * len(rows))(
            *(Input(x.ctypes.data, len(x), n) for x, n, _ in rows)
        )

        def measure(m, reps):
            start = perf_counter_ns()
            funcs[m](inp, len(rows), reps, output.ctypes.data)
            return perf_counter_ns() - start

        if not r:
            repeats = 1
            for m in methods:
                output.view(np.uint8).fill(0xA5)
                measure(m, 1)
                check(name, rows, output)
                if name == "probability":
                    if m == "candidate":
                        if division_free:
                            # Compare all bits with the prior Apple reduction.
                            direct = lib.probability0
                            direct.argtypes = funcs[m].argtypes
                            direct.restype = None
                            prior = np.empty_like(output)
                            direct(inp, len(rows), 1, prior.ctypes.data)
                            assert prior.tobytes() == output.tobytes()
                        # Two-coordinate results must agree bit for bit.
                        saved = output.copy()
                    elif m == "fma":
                        for j, (x, _, _) in enumerate(rows):
                            if len(x) == 4:
                                assert output[j].tobytes() == saved[j].tobytes()
                    errors[m] = max(
                        abs(float(value) - row[2])
                        for value, row in zip(output, rows, strict=True)
                    )
                if rounds > 1:
                    while measure(m, repeats) < 1_000_000:
                        repeats *= 2
            continue
        order = list(methods)
        rng.shuffle(order)
        for m in order:
            elapsed = measure(m, repeats)
            check(name, rows, output)
            times[m].append(elapsed / (repeats * len(rows)))
    if name in {"group", "linear"}:
        check_blocks(name, rows, funcs["candidate"])
    med = {m: median(t) for m, t in times.items()}
    wins = {
        m: sum(a < b for a, b in zip(times["candidate"], times[m], strict=True))
        for m in refs
    }
    fastest = min(refs, key=med.get)
    # The default Apple path uses the same FMA and divide as its control.
    same = (
        label == "forte"
        and platform.machine() != "x86_64"
        and funcs["candidate"] is lib.probability0
    )
    passed = (
        not same
        and rounds == 21
        and all(med["candidate"] <= 0.95 * med[m] and wins[m] >= 18 for m in refs)
    )
    return dict(
        dataset=label,
        cases=len(rows),
        median_ns=med,
        max_abs_error=errors,
        wins=wins,
        fastest_reference=fastest,
        ratio=med[fastest] / med["candidate"],
        identical=same,
        win=passed,
        repeats=repeats,
        rounds_ns={
            key: [round(sample, 6) for sample in values]
            for key, values in times.items()
        },
    )


def native_features(flags):
    # Hosts with the same model name can expose different vector widths.
    definitions = subprocess.check_output(
        ["c++", *flags, "-dM", "-E", "-x", "c++", "-"], input="", text=True
    )
    enabled = {
        line.split()[1]
        for line in definitions.splitlines()
        if line.startswith("#define ")
    }
    features = (
        "__ARM_NEON",
        "__AVX2__",
        "__AVX512BW__",
        "__AVX512F__",
        "__BMI2__",
        "__FMA__",
        "__tune_znver4__",
    )
    return [name.strip("_") for name in features if name in enabled]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, choices=(1, 7, 21), default=21)
    parser.add_argument(
        "--division-free",
        action="store_true",
        help="test the ARM64 probability alternative",
    )
    args = parser.parse_args()
    if args.division_free and platform.machine() != "arm64":
        parser.error("--division-free requires ARM64")
    if sys.byteorder != "little" or not __debug__:
        raise RuntimeError("Run on a little-endian host with Python checks enabled")
    flags = [
        "-std=c++17",
        "-O3",
        "-march=native",
        "-ffp-contract=off",
        "-fPIC",
        "-shared",
    ]
    with tempfile.TemporaryDirectory() as tmp:
        binary = Path(tmp) / "kernels.so"
        subprocess.run(
            [
                "c++",
                *flags,
                str(Path(__file__).with_name("kernels.cpp")),
                "-o",
                str(binary),
            ],
            check=True,
        )
        lib = ct.CDLL(str(binary))
        results = [
            race(lib, *batch, args.rounds, args.division_free) for batch in workloads()
        ]
        assert [r["cases"] for r in results] == [
            9,
            64,
            1024,
            96,
            11,
            122,
            7,
            128,
            3,
            15,
            247,
        ]
        if args.division_free:
            check_probability_batches(lib)
        counts = {}
        for name, rows, refs in stress():
            race(lib, "stress", name, rows, refs, 1, args.division_free)
            counts["group" if name == "multiple" else name] = len(rows)
        edges = list(states(normalization_edges()))
        edge_report = race(
            lib,
            "stress",
            "probability",
            edges,
            ("direct", "fma"),
            1,
            args.division_free,
        )
    wins = {
        name: all(results[j]["win"] for j in group)
        for name, group in {
            "backtracking": [0, 1],
            "polynomial_learning": [2, 3],
            "simon": [4, 5],
            "amplitude_estimation": [6, 7],
            "group_testing": [8, 9, 10],
        }.items()
    }
    print(
        json.dumps(
            dict(
                cpu=platform.machine(),
                compiler=subprocess.check_output(
                    ["c++", "--version"], text=True
                ).splitlines()[0],
                flags=flags,
                native_features=native_features(flags[:-1]),
                rounds=args.rounds,
                division_free=args.division_free,
                checks=counts,
                normalization_edges=len(edges),
                edge_max_abs_error=edge_report["max_abs_error"],
                task_wins=wins,
                results=results,
            ),
            indent=2,
            allow_nan=False,
        )
    )


if __name__ == "__main__":
    main()
