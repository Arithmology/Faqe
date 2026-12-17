"""Exhaustive capped sampling and comparison against independent statevectors."""

import random
from collections import Counter
from fractions import Fraction
from itertools import product

from faqe.circuits import complete, paired
from faqe.circuits.histories import Plan
from faqe.circuits.interference import PhasePlan, compile_exact
from faqe.circuits.local_program import Circuit, Parity, Wire
from faqe.circuits.rings import Ring

from . import history_tests as prior
from .trials import Fork


class Branches(prior.Decisions):
    def getrandbits(self, k):
        return self.index(1 << k)


def classify(c, j):
    ref = prior.reference(c)
    logs = []
    for limit in (0, 4, 65536):
        p = compile_exact(c, cells=limit)
        assert not isinstance(p, Ring)
        obs = prior.Audit()
        found = [0] * len(ref)
        if isinstance(p, Plan):
            cur = p.cursor(obs)
            for x in range(1 << len(p.outputs)):
                cur.seek(x ^ (x >> 1))
                found[cur.word] = cur.mass()
            obs.verify(cur.stats())
            kind = "general"
        else:
            assert isinstance(p, PhasePlan)
            for x in range(1 << len(p.outputs)):
                w = p.word(x)
                assert not found[w]
                found[w] = p.weight(w)
            kind = "defect" if p.boundary else "phase" if p.weights else "uniform"
        assert sum(found) == p.norm
        assert all(x * sum(ref) == y * p.norm for x, y in zip(found, ref, strict=True))
        obs = prior.Audit()
        w, s = p.draw(
            176 + j, 17, watch=obs, budget=min((176 + j) % 6, 1 << len(p.outputs))
        )
        obs.verify(s)
        assert s["cells"] <= limit and len(w) == 17 and all(ref[x] for x in w)
        if logs:
            assert logs[0][0] == w
        logs.append((w, s))
    return kind, logs[-1][1]


def randomized():
    stats = Counter()
    rng = random.Random(926150)
    for j in range(512):
        c = prior.random_circuit(rng, j)
        kind, s = classify(c, j)
        stats[kind] += 1
        stats["scores"] += s["calls"]
        stats["paths"] += s["paths"]
        stats["words"] += 1 << c.n
    # Dense quadratic sums with random orientation and permuted output bits.
    rng = random.Random(6544)
    for j in range(256):
        n = rng.randrange(1, 7)
        ops = []
        for _ in range(rng.randrange(2, 7)):
            for q in range(n):
                ops.append(Wire(q, 1, rng.choice([1, -1, 1j, -1j])))
            for _ in range(n // 2):
                a, b = rng.sample(range(n), 2)
                ops.append(Parity(a, b, rng.choice([1 + 1j, 1 - 1j, 1j])))
        c = Circuit(n, tuple(ops), tuple(rng.sample(range(n), n)), len(ops))
        # Compare small-vector probabilities with exact arithmetic even
        # when the older zero-cache route would need billions of paths.
        assert classify(c, j)[0] == "uniform"
    return stats


def word_law(c):
    p = compile_exact(c)
    assert isinstance(p, Ring)
    ref = prior.reference(c)
    full = sum(ref)
    cap = 8 * full
    target = [min(x << c.n, cap) for x in ref]
    rows = [p.row(t) for t in range(0, p.m + 1 if p.cycle else 1, 2)]
    clipped = sum(row[-2] for row in rows)
    total = sum(row[1][-1] for row in rows)
    assert clipped == sum((x << c.n) > cap for x in ref)
    # Check every group, both endpoint ranks, and every microstate.
    # Replay the subset and orientation draws with exact probability.
    observed = Counter()
    choices = Branches()
    for row in rows:
        groups, ends = row[:2]
        prefix = 0
        for i, (t, a, cut, base, copies, low) in enumerate(groups):
            sums, counts = row[2:4]
            start = prefix
            for b in range(t + 1):
                delta = (
                    base * (sums[b + 1] - sums[b])
                    if b < cut
                    else p.cap * (counts[b + 1] - counts[b])
                )
                size = delta * copies
                if not size:
                    continue
                assert (
                    p.locate(row, prefix)
                    == p.locate(row, prefix + size - 1)
                    == (t, a, b)
                )
                prefix += size
                queue = [((), Fraction(size, total))]
                while queue:
                    choices.path, value = queue.pop()
                    choices.at = 0
                    try:
                        w = p.word(t, a, b, choices)
                    except Fork as e:
                        queue.extend(
                            (choices.path + (v,), value * q) for v, q in e.args[0]
                        )
                    else:
                        assert choices.at == len(choices.path)
                        observed[w] += value
            assert prefix == ends[i] and prefix > start
        assert prefix == ends[-1]
    assert sum(observed.values()) == 1
    assert all(observed[w] == Fraction(a, sum(target)) for w, a in enumerate(target))
    return dict(
        n=c.n,
        cycle=p.cycle,
        tuples=len(ref),
        nonzero=sum(x > 0 for x in ref),
        clipped=clipped,
    )


def rings():
    rows = []
    for n, linked in product((4, 6, 8), [False, True]):
        c = paired(n, linked)
        rows.append(word_law(c))
        for d, f, a, b in (
            (1 + 1j, 7 + 1j, 1, 1),
            (3 - 2j, 1 + 2j, 1, 1),
            (2 + 1j, 1 - 3j, -2, 3),
        ):
            # Use two nonzero mixing entries. The deterministic case
            # belongs to a different route and is included in random tests.
            ops = []
            for j, op in enumerate(c.ops):
                if isinstance(op, Parity):
                    op = Parity(op.q, op.other, d if j < n + n // 2 else f)
                elif isinstance(op, Wire) and op.a == 32:
                    op = Wire(op.q, a, b)
                ops.append(op)
            row = Circuit(n, tuple(ops), tuple(reversed(range(n))), len(ops))
            rows.append(word_law(row))
    assert any(q["clipped"] for q in rows) and any(
        q["nonzero"] < q["tuples"] for q in rows
    )
    return rows


def adverse():
    rows = []
    for n in (8, 16):
        target = prior.last_word(n, 65536)["target"]
        ops = [Wire(i, 1, 1) for i in range(n)]
        ops.extend(Wire(i, 1, 1 if (target >> i) & 1 else -1) for i in range(n))
        p = compile_exact(Circuit(n, tuple(ops), tuple(range(n)), len(ops)))
        ys, s = p.draw(69823 + n, 100)
        assert ys == [target] * 100 and s["calls"] == s["paths"] == 0
        rows.append(dict(n=n, target=target, **s))
    # One tiny but exact deviation must disable the phase shortcut.
    raw = complete(8)
    ops = list(raw.ops)
    ops[0] = Wire(0, 1, 1.0000000000000002)
    altered = compile_exact(Circuit(8, tuple(ops), raw.measure, len(ops)))
    assert isinstance(altered, PhasePlan) and altered.boundary
    assert (
        sum(altered.weight(altered.word(i)) for i in range(1 << len(altered.outputs)))
        == altered.norm
    )
    assert any(
        altered.weight(altered.word(i))
        for i in range(1 << len(altered.outputs))
        if altered.word(i) not in (0, 255)
    )
    p = compile_exact(Circuit(1, (Wire(0, 1.0, 5e-324),), (0,), 1))
    assert p.weight(1) == 1 and p.norm == (1 << 2148) + 1
    for i in range(4):
        assert isinstance(compile_exact(paired(8, True), cells=i), Plan)
    return rows


def test_independent_probabilities():
    stats = randomized()
    assert stats["words"] == 10352
    assert stats["general"] == 187


def test_output_law():
    laws = prior.exact_laws(compile_exact, Branches)
    assert sum(q["tuples"] for q in laws) == 4752
    assert sum(q["tuples"] for q in rings()) == 2688


def test_adverse():
    adverse()
