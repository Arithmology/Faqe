"""Replays and controls for discovery algorithms. Hardware never enters solve()."""

import json
import math
import mmap
import re
from itertools import combinations
from statistics import mean
from time import perf_counter

import numpy as np

from . import discovery as alg
from .datasets import fetch

ARIA = "https://github.com/reecejrobertson/simons-algorithm/tree/c3af1901916f8b29dfaa4605b34176ed7f7daabf/data/IonQAria"
FORTE = "https://github.com/ionq-publications/forte_aq29_data/tree/3713aaa8104c33f288096dc45f12371ee54ccfa5"


def _paired(cases, local, reference):
    """Time both solvers on identical prepared inputs, excluding case generation."""
    hits = control = 0
    local_time = reference_time = 0
    for i, (args, expected) in enumerate(cases, 1):
        start = perf_counter()
        actual = local(*args)
        mid = perf_counter()
        classical = reference(*args)
        end = perf_counter()
        local_time += mid - start
        reference_time += end - mid
        hits += int(actual == expected)
        control += int(classical == expected)
    return dict(
        cases=i,
        local=hits / i,
        reference=control / i,
        local_seconds=local_time,
        reference_seconds=reference_time,
    )


def _anf(table, degree):
    # Classical Boolean Möbius inversion.
    a = np.array(table, dtype=np.uint8)
    step = 1
    while step < len(a):
        blocks = a.reshape(-1, 2, step)
        blocks[:, 1] ^= blocks[:, 0]
        step *= 2
    return np.flatnonzero(a).tolist()


def _linear():
    points = np.arange(1024, dtype=np.uint16)
    for mask in range(1024):
        table = np.bitwise_count(points & mask) & 1
        yield (table, 1), [1 << i for i in range(10) if mask >> i & 1]


def _nonlinear():
    rng = np.random.default_rng(3742)
    points = np.arange(256, dtype=np.uint16)
    for d in (2, 3, 4):
        eligible = np.array([j for j in range(256) if j.bit_count() <= d])
        for _ in range(32):
            terms = eligible[rng.random(len(eligible)) < 0.25]
            # Evaluate the monomials directly, independent of the inversion used to grade.
            values = (points[:, None] & terms) == terms
            table = values.sum(axis=1, dtype=np.uint8) & 1
            yield (table, d), terms.tolist()


def _poly():
    def learn(table, d):
        return alg.polynomial_learning(table, d)["terms"]

    def linear_control(table, d):
        return [1 << i for i in range(10) if table[1 << i]]

    return dict(
        mode="published",
        evidence="special_case",
        scope="10-bit homogeneous linear only, ancilla conditioned",
        source="https://arxiv.org/pdf/1903.08181#page=4",
        device="11-ion processor",
        metric="exact_mask_rate",
        **_paired(_linear(), learn, linear_control),
        reference_method="singleton lookups",
        hardware=0.78,
        controls=dict(
            hardware=None,
            scope="8 bits, degree bounds 2 through 4",
            reference_method="Möbius transform",
            **_paired(_nonlinear(), learn, _anf),
        ),
    )


def _pool(n, mask):
    return [int(bool(x & mask)) for x in range(1 << n)]


def _groups():
    def items(mask):
        return [i for i in range(mask.bit_length()) if mask >> i & 1]

    def learn(table, shots, seed):
        result = alg.group_testing(table, shots, seed)
        return result["items"] if result["complete"] else None

    def singletons(table, shots, seed):
        return [i for i in range(len(table).bit_length() - 1) if table[1 << i]]

    # Table 3. All three weight-one oracles, where BV and pooled OR coincide.
    rates = {3: 0.42, 5: 0.70, 7: 0.54}
    published = [((_pool(n, 1), 1, n), [0]) for n in rates]
    stress = (
        ((_pool(8, s), 16, seed), items(s))
        for s in range(256)
        if s.bit_count() >= 2
        for seed in range(16)
    )
    return dict(
        mode="published",
        evidence="special_case",
        scope="BV single positive item, widths 3, 5, 7 only",
        source="https://arxiv.org/pdf/1903.03276#page=15",
        device="IBM Rueschlikon",
        metric="exact_set_rate",
        **_paired(published, learn, singletons),
        hardware=mean(rates.values()),
        reference_method="singleton lookups",
        initial_control=_paired(
            (
                ((_pool(8, s), 16, s), items(s))
                for s in range(256)
                if s.bit_count() >= 2
            ),
            learn,
            singletons,
        ),
        published_rates={str(k): v for k, v in rates.items()},
        controls=dict(
            hardware=None,
            scope="247 eight-item pools, at least two positives, 16 seeds, up to 16 phase queries",
            **_paired(stress, learn, singletons),
        ),
    )


def _collision(table, shots, seed):
    seen = {}
    for i, label in enumerate(table):
        if label in seen:
            return seen[label] ^ i
        seen[label] = i
    return 0


def _scores(values, histogram, ideal, n):
    """Use one packed vote transform per block of complete batches."""
    width = 4 * n
    size = 1 << n
    batches = len(values) // width
    chunks = np.asarray(values[: batches * width]).reshape(batches, width)
    hits = sum(alg._period(n, chunk) == size - 1 for chunk in chunks)
    vote_hits = 0
    block = max(1, 65536 // size)
    for i in range(0, batches, block):
        part = chunks[i : i + block]
        # At most 48 observations per row. Every signed partial sum fits.
        votes = np.zeros((len(part), size), dtype=np.int16)
        np.add.at(votes, (np.arange(len(part))[:, None], part), 1)
        stride = 1
        while stride < size:
            rows = votes.reshape(-1, 2, stride)
            x, y = rows[:, 0], rows[:, 1]
            x[:], y[:] = x + y, x - y
            stride *= 2
        # The true nonzero period must outrank every alternative. Ties fail.
        vote_hits += int((votes[:, -1] > votes[:, 1:-1].max(axis=1)).sum())
    return dict(
        valid=float(histogram[ideal > 0].sum() / 8200),
        tv=float(np.abs(histogram / 8200 - ideal).sum() / 2),
        rank=hits / batches,
        agreement=vote_hits / batches,
    )


def _varied():
    rng = np.random.default_rng(17431)
    for n in range(2, 10):
        for _ in range(16):
            period = int(rng.integers(1 << n))
            perm = rng.permutation(1 << n).tolist()
            yield (
                (
                    [perm[min(x, x ^ period)] for x in range(1 << n)],
                    4 * n,
                    int(rng.integers(1 << 32)),
                ),
                period,
            )


def _aria_table(n):
    # The published circuit copies x then XORs its first bit into all outputs.
    return [x ^ ((x & 1) * ((1 << n) - 1)) for x in range(1 << n)]


def _simon():
    rows = []
    for n in range(2, 13):
        size = 1 << n
        table = _aria_table(n)
        ideal = np.array(
            [2 / size if x.bit_count() % 2 == 0 else 0 for x in range(size)]
        )
        for rep in (1, 2):
            seed = 1200 * n + rep
            # The pinned files are flat dictionaries of unsigned integer
            # labels and numeric frequencies. Avoid a Python syntax tree.
            raw = fetch(f"aria-n{n}i{rep}.txt").read_bytes()
            pairs = np.fromstring(
                raw.translate(bytes.maketrans(b"{}:,", b"    ")), sep=" "
            ).reshape(-1, 2)
            labels = pairs[:, 0].astype(np.int64)
            if np.any(labels != pairs[:, 0]) or len(pairs) != raw.count(b":"):
                raise ValueError("Invalid Aria labels")
            counts = np.bincount(
                labels % size, weights=np.rint(pairs[:, 1] * 8200), minlength=size
            ).astype(int)
            if counts.sum() != 8200 or min(counts) < 0:
                raise ValueError("Invalid Aria frequencies")
            recorded = np.repeat(np.arange(size), counts)
            np.random.default_rng(seed).shuffle(recorded)
            samples = alg.simon(table, 8200, seed)["samples"]

            local = _scores(samples, np.bincount(samples, minlength=size), ideal, n)
            measured = _scores(recorded, counts, ideal, n)
            rows.append(
                dict(
                    n=n,
                    rep=rep,
                    batches=8200 // (4 * n),
                    local=local,
                    hardware=measured,
                    reference=float(_collision(table, 0, 0) == size - 1),
                )
            )

    return dict(
        mode="archive",
        evidence="measured",
        scope="all-ones periods, 4n samples per batch, rank decoder",
        source=ARIA,
        device="IonQ Aria",
        cases=len(rows),
        shots=8200 * len(rows),
        metric="exact_period_rate",
        reference_method="first collision on the same table",
        reference=mean(r["reference"] for r in rows),
        **{side: mean(r[side]["rank"] for r in rows) for side in ("local", "hardware")},
        diagnostics={
            metric: {
                side: mean(r[side][metric] for r in rows)
                for side in ("local", "hardware")
            }
            for metric in ("valid", "tv", "agreement")
        },
        runs=rows,
        controls=dict(
            scope="randomized labels and periods",
            hardware=None,
            **_paired(_varied(), lambda *args: alg.simon(*args)["period"], _collision),
        ),
    )


def _forte_columns(*, inputs_only=False):
    """Read the AE prefix of the verified column-oriented Forte archive."""
    decoder = json.JSONDecoder()
    with (
        fetch("forte-AQ.json").open("rb") as file,
        mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as archive,
    ):

        def column(name, limit):
            marker = f'"{name}":'.encode()
            start = archive.find(marker)
            if start < 0:
                raise ValueError(f"Missing Forte column {name}")
            pos = start + len(marker)
            return archive[pos : pos + limit].decode("ascii")

        types, _ = decoder.raw_decode(column("circuit_type", 8192))
        keys = [key for key, kind in types.items() if kind == "ae"]
        if keys != [str(i) for i in range(22)]:
            raise ValueError("Unexpected Forte AE rows")
        data = {}
        columns = ("circuit_name", "circuit_width")
        if not inputs_only:
            columns += (
                "repetition",
                "ideal_probabilities",
                "measured_variant_probabilities",
                "variant_num_shots",
            )
        for name in columns:
            # The pinned file has compact ASCII JSON. Decode exactly the
            # requested rows, without allocating the 236 unrelated records.
            text = column(
                name, 524288 if name == "measured_variant_probabilities" else 8192
            )
            entries = data[name] = {}
            pos = 1
            for key in keys:
                if text[pos - 1] != ("{" if pos == 1 else ","):
                    raise ValueError("Unexpected Forte column format")
                found, pos = decoder.raw_decode(text, pos)
                if key != found or text[pos] != ":":
                    raise ValueError("Misaligned Forte rows")
                entries[key], pos = decoder.raw_decode(text, pos + 1)
                pos += 1
        return data


def _forte_state(name, n):
    # First RY on the objective, followed by its entangling CNOT.
    circuit = fetch(name + ".qasm").read_text()
    theta = re.search(
        rf"ry\(([^)]+)\) q\[{n - 1}\];\ncx q\[{n - 1}\],q\[{n - 2}\];", circuit
    )[1]
    angle = {"pi/2": math.pi / 2, "pi": math.pi}.get(theta)
    if angle is None:
        angle = float(theta)
    return [math.cos(angle / 2), 0, 0, math.sin(angle / 2)]


def _off_grid():
    rng = np.random.default_rng(411)
    for _ in range(128):
        yield rng.normal(size=16)


def _amplitude():
    data = _forte_columns()
    instances = {}
    rows = []
    for row, name in data["circuit_name"].items():
        n = data["circuit_width"][row]
        size = 1 << (n - 2)
        if name not in instances:
            state = _forte_state(name, n)
            start = perf_counter()
            estimate = alg.amplitude_estimation(state, [2, 3], n - 2)
            mid = perf_counter()
            target = sum(x * x for x in state[2:]) / sum(x * x for x in state)
            end = perf_counter()
            instances[name] = (target, estimate, mid - start, end - mid)
        target, estimate, _, _ = instances[name]

        def marginal(distribution):
            weights = np.zeros(size // 2 + 1)
            for key, probability in distribution.items():
                phase = int(key) % size
                weights[min(phase, size - phase)] += probability
            return weights

        local = np.array(estimate["probabilities"])
        gap = float(np.max(np.abs(local - marginal(data["ideal_probabilities"][row]))))
        if gap > 1e-6:
            raise ArithmeticError("QAE disagrees with archived ideal phase bins")
        shots = data["variant_num_shots"][row]
        measured = np.average(
            [marginal(p) for p in data["measured_variant_probabilities"][row]],
            axis=0,
            weights=shots,
        )
        if abs(measured.sum() - 1) > 1e-6:
            raise ArithmeticError("Incomplete Forte distribution")
        loss = np.abs(np.array(estimate["values"]) - target)
        rows.append(
            dict(
                circuit=name,
                repeat=data["repetition"][row],
                shots=sum(shots),
                target=target,
                local=float(loss @ local),
                hardware=float(loss @ measured),
                ideal_max_delta=gap,
            )
        )
    if len(instances) != 9 or len(rows) != 22:
        raise ArithmeticError("Incomplete Forte run")
    # Off-grid control. The archive is concentrated near phase-grid points.
    off_grid = []
    for amplitudes in _off_grid():
        probability = float((amplitudes[1::2] ** 2).sum() / (amplitudes**2).sum())
        prediction = alg.amplitude_estimation(amplitudes, list(range(1, 16, 2)), 5)
        off_grid.append(
            float(
                np.abs(np.array(prediction["values"]) - probability)
                @ prediction["probabilities"]
            )
        )
    return dict(
        mode="archive",
        evidence="measured",
        source=FORTE,
        device="IonQ Forte",
        scope="4–7 qubits, raw variants weighted by shots",
        metric="expected_single_shot_absolute_error",
        cases=len(rows),
        circuits=len(instances),
        controls=dict(
            scope="16 amplitudes, 5 phase bits, random real states",
            cases=len(off_grid),
            hardware=None,
            local=mean(off_grid),
            reference=0.0,
        ),
        shots=sum(r["shots"] for r in rows),
        local=mean(r["local"] for r in rows),
        hardware=mean(r["hardware"] for r in rows),
        reference=0.0,
        reference_method="direct good-state probability",
        runs=rows,
        local_seconds=sum(r[2] for r in instances.values()),
        reference_seconds=sum(r[3] for r in instances.values()),
    )


def _satisfies(x, clauses):
    return all(
        any(bool(x & (1 << (abs(j) - 1))) == (j > 0) for j in c) for c in clauses
    )


def _sudoku(holes):
    # Qrisp Fig. 6. Only the revealed digits constrain a missing cell.
    grid = list("1234341221434321")
    missing = [1, 3, 5, 7, 8, 10, 13, 14, 15][:holes]
    for i in missing:
        grid[i] = "."
    units = [list(range(i * 4, i * 4 + 4)) for i in range(4)]
    units += [list(range(i, 16, 4)) for i in range(4)]
    units += [[i, i + 1, i + 4, i + 5] for i in (0, 2, 8, 10)]
    digits = set("1234")
    domains = [
        sorted(digits - {grid[j] for unit in units if i in unit for j in unit})
        for i in missing
    ]
    # At most two candidates per blank on these grids. Lock singleton bits.
    clauses = [[-j] for j, domain in enumerate(domains, 1) if len(domain) == 1]
    for a, b in combinations(range(holes), 2):
        if any(missing[a] in u and missing[b] in u for u in units):
            for value in sorted(set(domains[a]) & set(domains[b])):
                clauses.append(
                    [-(j + 1) if domains[j].index(value) else j + 1 for j in (a, b)]
                )

    def valid(x):
        if x is None:
            return False
        completed = grid.copy()
        for j, i in enumerate(missing):
            pick = x >> j & 1
            if pick >= len(domains[j]):
                return False
            completed[i] = domains[j][pick]
        return all({completed[i] for i in u} == digits for u in units)

    return (holes, clauses, valid), True


def _cnfs():
    rng = np.random.default_rng(2407)
    for _ in range(64):
        clauses = [
            (rng.choice(7, 3, replace=False) + 1) * rng.choice([-1, 1], 3)
            for _ in range(28)
        ]
        yield [c.tolist() for c in clauses]


def _walk():
    def search(n, clauses, valid):
        witness = alg.backtracking(n, clauses, 3)["assignment"]
        if witness is not None and not valid(witness):
            raise ArithmeticError("Invalid Sudoku witness")
        return witness is not None

    def control(n, clauses, valid):
        return any(_satisfies(x, clauses) and valid(x) for x in range(1 << n))

    puzzles = _paired((_sudoku(k) for k in range(1, 10)), search, control)
    positives = found = negative = wrong = 0
    for clauses in _cnfs():
        sat = any(_satisfies(x, clauses) for x in range(128))
        r = alg.backtracking(7, clauses, 6)
        predicted = r["zero_phase_probability"] >= 0.375
        wrong += int(predicted != sat)
        if sat:
            positives += 1
            if r["assignment"] is not None:
                found += int(_satisfies(r["assignment"], clauses))
        else:
            negative += 1
            if r["assignment"] is not None:
                raise ArithmeticError("False witness")
    return dict(
        mode="control",
        evidence="no_matching_hardware",
        scope="Qrisp 4x4 Sudoku, one through nine blanks, binary encoding",
        source="https://arxiv.org/pdf/2402.10060#page=14",
        metric="verified_witness_rate",
        **puzzles,
        hardware=None,
        published_simulation="Qrisp reported solutions up to nine blanks with a different tree and sampling procedure",
        reference_method="exhaustive search on identical clauses",
        controls=dict(
            scope="64 random 7-variable 3-CNFs",
            hardware=None,
            satisfiable=positives,
            verified_witnesses=found,
            unsatisfiable=negative,
            detector_errors=wrong,
        ),
    )


def compare(task):
    return {
        "backtracking": _walk,
        "simon": _simon,
        "polynomial_learning": _poly,
        "amplitude_estimation": _amplitude,
        "group_testing": _groups,
    }[task]()
