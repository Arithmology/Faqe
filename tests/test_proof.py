"""The independent checker against every possible answer to small requests."""

import json
import random
import subprocess
import sys
from collections import Counter
from fractions import Fraction
from itertools import combinations, product
from pathlib import Path

import numpy as np
import pytest

from verification.proof import check

CHECKER = Path(__file__).resolve().parents[1] / "verification/proof.py"


def accepts(request, answer):
    try:
        return bool(check(request, answer))
    except ValueError:
        return False


@pytest.mark.parametrize(
    "weights", [(1, -1, 2, -3), (0.1, 0.7, -1e-9, 3e15, 0), (5e-324, -1e-310, 1e-300)]
)
def test_every_cut(weights):
    rng = random.Random(8227)
    for case in range(60):
        n = 2 + case % 5
        # Parallel edges add up, and any order proves the same result.
        edges = [
            [*rng.sample(range(n), 2), rng.choice(weights)]
            for _ in range(rng.randrange(3 * n))
        ]
        request = dict(task="maxcut", n=n, edges=edges)
        proof = dict(elimination_order=rng.sample(range(n), n))
        cuts = {
            x: sum(Fraction(w) for u, v, w in edges if x[u] != x[v])
            for x in product((0, 1), repeat=n)
        }
        for x, cut in cuts.items():
            answer = dict(best=float(cut), answer=x, proof=proof)
            if cut == max(cuts.values()):
                assert (
                    check(request, answer) == f"No cut weighs more than {float(cut)}."
                )
            else:
                with pytest.raises(ValueError, match="larger cut"):
                    check(request, answer)


def test_every_set():
    rng = random.Random(8227)
    for case in range(120):
        n = 1 + case % 7
        edges = [rng.sample(range(n), 2) for _ in range(rng.randrange(3 * n) * (n > 1))]
        request = dict(task="independent_set", n=n, edges=edges)
        order = rng.sample(range(n), n)
        sets = {s: not any(s >> u & s >> v & 1 for u, v in edges) for s in range(2**n)}
        largest = max(s.bit_count() for s, independent in sets.items() if independent)
        for s, independent in sets.items():
            chosen = [v for v in range(n) if s >> v & 1]
            right = independent and len(chosen) == largest
            for kind in ("elimination_order", "search_order"):
                answer = dict(best=len(chosen), answer=chosen, proof={kind: order})
                assert accepts(request, answer) == right


def test_dense_sets():
    """Graphs beyond 64 vertices whose largest sets are known. Two triples of nine numbers
    are joined if they share none, so a largest set has all 28 triples with one number."""
    triples = [*combinations(range(9), 3)]
    pairs = [*combinations(range(12), 2)]
    for groups, size in ((triples, 28), (pairs, 11)):
        n = len(groups)
        edges = [
            (i, j)
            for (i, a), (j, b) in combinations(enumerate(groups), 2)
            if not {*a} & {*b}
        ]
        request = dict(task="independent_set", n=n, edges=edges)
        chosen = [i for i, group in enumerate(groups) if 0 in group]
        assert len(chosen) == size
        proof = dict(search_order=random.Random(8227).sample(range(n), n))
        assert accepts(request, dict(best=size, answer=chosen, proof=proof))
        fewer = dict(best=size - 1, answer=chosen[1:], proof=proof)
        assert not accepts(request, fewer)


def test_every_packing():
    rng = random.Random(8227)
    for case in range(240):
        n, m = 1 + case % 6, 1 + case % 3
        amounts = [(0, 1, 2, 3, 5), (1, 10**12, 10**12 - 1, 7)][case % 2]
        values = rng.choices(amounts, k=n)
        weights = [rng.choices(amounts, k=n) for _ in range(m)]
        capacity = [rng.choice(amounts) + rng.choice(amounts) + 1 for _ in range(m)]
        request = dict(
            task="knapsack", values=values, weights=weights, capacity=capacity
        )
        # Any prices prove the same result.
        prices = rng.choices([0, 0.3, 1, 7.5, 1e300, 5e-324], k=m)
        worth = {}
        for x in product((0, 1), repeat=n):
            uses = [sum(a * b for a, b in zip(x, w)) for w in weights]
            fits = all(a <= c for a, c in zip(uses, capacity))
            worth[x] = fits, sum(a * v for a, v in zip(x, values))
        best = max(v for fits, v in worth.values() if fits)
        for x, (fits, v) in worth.items():
            answer = dict(best=v, answer=x, proof=dict(prices=prices))
            assert accepts(request, answer) == (fits and v == best)


def test_every_assignment():
    rng = random.Random(8227)
    settled = {True: 0, False: 0}
    for case in range(200):
        n = 1 + case % 5
        clauses = [
            [rng.choice([1, -1]) * rng.randint(1, n) for _ in range(rng.randrange(4))]
            for _ in range(rng.randrange(1 + 3 * n))
        ]
        request = dict(task="backtracking", n=n, clauses=clauses)
        works = [
            all(any((x[abs(v) - 1] == 1) == (v > 0) for v in c) for c in clauses)
            for x in (tuple(s >> i & 1 for i in range(n)) for s in range(2**n))
        ]
        settled[any(works)] += 1
        for x, right in enumerate(works):
            assert accepts(request, dict(status="found", assignment=x)) == right
        none = dict(status="none", assignment=None)
        assert accepts(request, none) == (not any(works))
        assert not accepts(request, dict(status="unknown", assignment=None))
    assert min(settled.values()) > 20


def test_every_table():
    subsets = [[i for i in range(8) if s >> i & 1] for s in range(256)]
    for table in product((0, 1), repeat=8):
        # A term is present if the function is one on an odd number of its subsets.
        right = [
            t for t in range(8) if sum(table[s] for s in range(8) if s & t == s) % 2
        ]
        request = dict(task="polynomial_learning", table=table)
        for terms in subsets:
            assert accepts(request, dict(terms=terms)) == (terms == right)
    rng = random.Random(8227)
    for period in range(8):
        labels = rng.sample(range(100), 8)
        table = [labels[min(x, x ^ period)] for x in range(8)]
        for guess in (*range(-1, 9), None):
            right = guess == period
            assert accepts(dict(task="simon", table=table), dict(period=guess)) == right
    with pytest.raises(ValueError, match="the samples left the period open"):
        check(dict(task="simon", table=table), dict(period=None))
    for positive in range(8):
        request = dict(
            task="group_testing", table=[int(x & positive > 0) for x in range(8)]
        )
        for items in subsets[:16]:
            right = sum(1 << i for i in items) == positive
            assert accepts(request, dict(items=items, complete=True)) == right
            assert not accepts(request, dict(items=items, complete=False))


@pytest.mark.parametrize("n", [2, 4, 6, 8])
def test_spin(n):
    """Compare with the full state of the chain, without any use of its symmetries."""
    z = np.array([1 - 2 * (np.arange(2**n) >> i & 1) for i in range(n)])
    energy = np.diag(0.2 * z.sum(axis=0))
    for i in range(n):
        for s in range(2**n):
            energy[s, s ^ (1 << i) ^ (1 << (i + 1) % n)] += 1
    levels, states = np.linalg.eigh(energy)
    times = [0, 0.25, 1.5, 40.0]
    waves = [states @ (np.exp(-1j * levels * t) * states[0]) for t in times]
    values = [float(z.mean(axis=0) @ abs(w) ** 2) for w in waves]
    request = dict(task="spin", n=n, times=times)
    answer = dict(magnetization=values, error_bound=1e-11)
    assert check(request, answer) == "No value is off by more than 1e-11."
    for i in range(len(times)):
        wrong = [v + 2e-11 * (i == j) for j, v in enumerate(values)]
        assert not accepts(request, answer | dict(magnetization=wrong))
    for part in (values[1:], values[:-1], [*values, 0]):
        assert not accepts(request, answer | dict(magnetization=part))


def test_amplitude():
    """Compare with the full register after phase estimation of the Grover step."""
    rng = np.random.default_rng(8227)
    cases = [([1, 0, 0, 0], [0]), ([1, 0, 0, 0], [1]), ([1, 1, 1, 1], [0, 3])]
    cases += [(rng.normal(size=4).tolist(), [0, 2]) for _ in range(20)]
    for state, good in cases:
        unit = np.array(state) / np.linalg.norm(state)
        sign = np.where(np.isin(np.arange(4), good), -1, 1)
        step = (2 * np.outer(unit, unit) - np.eye(4)) @ np.diag(sign)
        for bits in (1, 3, 5):
            size = 2**bits
            k = np.arange(size)
            register = [np.linalg.matrix_power(step, j) @ unit for j in k]
            phase = np.exp(-2j * np.pi * np.outer(k, k) / size) @ register / size
            chance = (abs(phase) ** 2).sum(axis=1)
            folded = np.bincount(np.minimum(k, size - k), weights=chance).tolist()
            values = (np.sin(np.pi * k[: size // 2 + 1] / size) ** 2).tolist()
            request = dict(
                task="amplitude_estimation", amplitudes=state, good=good, bits=bits
            )
            answer = dict(
                values=values,
                probabilities=folded,
                estimate=values[int(np.argmax(folded))],
                error_bound=np.pi / 2 ** (bits + 1),
            )
            assert check(request, answer)
            for estimate, p in zip(values, folded):
                right = p == max(folded)
                assert accepts(request, answer | dict(estimate=estimate)) == right
            wrong = [p + 1e-8 * (i == bits) for i, p in enumerate(folded)]
            if len(wrong) > bits:
                assert not accepts(request, answer | dict(probabilities=wrong))
            assert not accepts(request, answer | dict(values=values[:-1]))
            exact = float((unit[good] ** 2).sum())
            error = abs(answer["estimate"] - exact)
            assert error < 1e-12 or not accepts(
                request, answer | dict(error_bound=error / 2)
            )


def small_problem(rng, task):
    """A request, every possible answer with its value, and what proves the best one."""
    n = rng.randint(2, 4)
    choices = [*product((0, 1), repeat=n)]
    if task == "knapsack":
        values = [rng.randrange(6) for _ in range(n)]
        weights = [[rng.randrange(6) for _ in range(n)] for _ in range(2)]
        capacity = [rng.randint(1, 9) for _ in range(2)]
        request = dict(task=task, values=values, weights=weights, capacity=capacity)
        worth = {
            x: sum(a * v for a, v in zip(x, values))
            if all(
                sum(a * b for a, b in zip(x, w)) <= c for w, c in zip(weights, capacity)
            )
            else None
            for x in choices
        }
        return request, worth, dict(prices=[rng.random() for _ in range(2)])
    edges = [rng.sample(range(n), 2) for _ in range(rng.randrange(2 * n))]
    order = rng.sample(range(n), n)
    if task == "maxcut":
        # Sums of these depend on the order in which they are added.
        edges = [[*e, rng.choice([0.1, 0.7, -0.3, 1e-3])] for e in edges]
        worth = {
            x: sum(w for u, v, w in reversed(edges) if x[u] != x[v]) for x in choices
        }
        proof = dict(elimination_order=order)
    else:
        worth = {}
        for x in choices:
            chosen = tuple(v for v in range(n) if x[v])
            fits = not any(x[u] and x[v] for u, v in edges)
            worth[chosen] = len(chosen) if fits else None
        proof = {rng.choice(["elimination_order", "search_order"]): order}
    return dict(task=task, n=n, edges=edges), worth, proof


VERDICTS = "invalid", "beaten", "open", "impossible", "best_possible"


@pytest.mark.parametrize("task", ["maxcut", "independent_set", "knapsack"])
def test_every_claim(task):
    rng = random.Random(8227)
    seen = Counter()
    for _ in range(12):
        request, worth, proof = small_problem(rng, task)
        valid = {x: v for x, v in worth.items() if v is not None}
        best = max(valid.values())
        near = 1e-10 if task == "maxcut" else 0
        claims = [dict(value=v) for v in (best, best + 1, best - 1, -1)]
        for x, v in [*worth.items(), ((0, 0, 0, 0, 1), None), ((7, 7), None)]:
            claims.append(dict(answer=x))
            claims += [dict(answer=x, value=y) for y in (v, best + 1) if y is not None]
        for x, v in valid.items():
            for kind in (proof, None):
                ours = dict(best=v, answer=x, proof=kind)
                holds = kind is None or v >= best - near
                for wrong in (dict(best=v + 1), dict(answer=[7] * 5)):
                    case = dict(request=request, claim=dict(value=v - 1))
                    assert not accepts(case, ours | wrong | dict(verdict="beaten"))
                for claim in claims:
                    found = worth.get(claim["answer"]) if "answer" in claim else None
                    stated = claim.get("value", found)
                    if "answer" in claim and (
                        found is None or abs(stated - found) > near
                    ):
                        right = "invalid"
                    elif stated < v - near:
                        right = "beaten"
                    elif kind is None:
                        right = "open"
                    else:
                        right = "impossible" if stated > v + near else "best_possible"
                    seen[right] += 1
                    case = dict(request=request, claim=claim)
                    for verdict in VERDICTS:
                        # The checker never confirms an open claim, since nothing settles it.
                        expected = holds and verdict == right != "open"
                        assert accepts(case, ours | dict(verdict=verdict)) == expected
    assert min(seen[verdict] for verdict in VERDICTS) > 50, seen


CUT = (
    dict(task="maxcut", n=3, edges=[[0, 1, 1], [1, 2, 2]]),
    dict(best=3, answer=[1, 0, 1], proof=dict(elimination_order=[0, 1, 2])),
)
SET = (
    dict(task="independent_set", n=3, edges=[[0, 1], [1, 2]]),
    dict(best=2, answer=[0, 2], proof=dict(elimination_order=[0, 1, 2])),
)
SEARCH = SET[0], SET[1] | dict(proof=dict(search_order=[0, 1, 2]))
PACK = (
    dict(task="knapsack", values=[5, 4], weights=[[2, 3]], capacity=[4]),
    dict(best=5, answer=[1, 0], proof=dict(prices=[1.5])),
)
POLYNOMIAL = dict(task="polynomial_learning", table=[0, 1]), dict(terms=[1])
SIMON = dict(task="simon", table=[4, 4]), dict(period=1)
GROUP = dict(task="group_testing", table=[0, 1]), dict(items=[0], complete=True)


@pytest.mark.parametrize(
    ("case", "change"),
    [
        (CUT, dict(proof=None)),
        (CUT, dict(proof=dict(elimination_order=[0, 1]))),
        (CUT, dict(proof=dict(elimination_order=[0, 1, 1]))),
        (CUT, dict(answer=[1, 0])),
        (CUT, dict(answer=[2, 0, 2])),
        (CUT, dict(answer=[1, 1, 1], best=0)),
        (CUT, dict(best=4)),
        (CUT, dict(best=float("nan"))),
        (SET, dict(proof=None)),
        (SET, dict(proof=dict(elimination_order=[0, 2]))),
        (SET, dict(answer=[1], best=1)),
        (SET, dict(answer=[0, 1])),
        (SET, dict(answer=[0, 0])),
        (SET, dict(answer=[0, 3])),
        (SET, dict(best=3)),
        (SEARCH, dict(proof=dict(search_order=[0, 2]))),
        (SEARCH, dict(proof=dict(search_order=[0, 1, 1]))),
        (SEARCH, dict(answer=[1], best=1)),
        (SEARCH, dict(answer=[0, 1])),
        (SEARCH, dict(best=3)),
        (PACK, dict(proof=None)),
        (PACK, dict(proof=dict(prices=[]))),
        (PACK, dict(proof=dict(prices=[-1]))),
        (PACK, dict(proof=dict(prices=[float("nan")]))),
        (PACK, dict(proof=dict(prices=[float("inf")]))),
        (PACK, dict(answer=[0, 1], best=4)),
        (PACK, dict(answer=[1, 1], best=9)),
        (PACK, dict(answer=[1])),
        (PACK, dict(best=6)),
        (POLYNOMIAL, dict(terms=[1, 2])),
        (POLYNOMIAL, dict(terms=[1, 1, 1])),
        (SIMON, dict(period=0)),
        (SIMON, dict(period=-1)),
        (GROUP, dict(items=[0, 1])),
        (GROUP, dict(items=[0, 0, 0])),
    ],
)
def test_rejects(case, change):
    request, answer = case
    assert check(request, answer)
    with pytest.raises(ValueError):
        check(request, answer | change)


def test_command(tmp_path):
    request, answer = CUT
    files = tmp_path / "request.json", tmp_path / "answer.json"

    def run(*texts):
        for file, text in zip(files, texts):
            file.write_text(json.dumps(text))
        out = subprocess.run(
            [sys.executable, "-I", CHECKER, *files], capture_output=True, text=True
        )
        return out.returncode, out.stdout + out.stderr

    assert run(request, answer) == (0, "Proven. No cut weighs more than 3.0.\n")
    assert run(request, answer | dict(best=4)) == (
        1,
        "Not proven: the answer weighs 3.0, not 4\n",
    )
    assert run(dict(request, task="rcs"), answer) == (
        1,
        "Not proven: rcs answers cannot be checked\n",
    )
    claim = dict(request=request, claim=dict(answer=[1, 1, 0]))
    assert run(claim, answer | dict(verdict="beaten")) == (
        0,
        "Proven. The claim is beaten by FAQE's answer. No cut weighs more than 3.0.\n",
    )
    assert run(claim, answer | dict(verdict="best_possible")) == (
        1,
        "Not proven: the claim is beaten, not best_possible\n",
    )
    for texts in (
        (claim, answer),
        (dict(claim, request=dict(task="rcs")), answer),
        (answer, request),
        (request, []),
        (dict(task="maxcut"), answer),
        (
            dict(task="spin", times=[0]),
            dict(magnetization=[float("nan")], error_bound=1),
        ),
    ):
        assert run(*texts) == (
            1,
            "Not proven: these files are not a request and its answer\n",
        )
