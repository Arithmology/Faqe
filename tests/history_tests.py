"""Small independent statevector and full ordered-law checks in the private bench."""

import math
import random
from collections import Counter
from fractions import Fraction
from itertools import product

from faqe.circuits.histories import Plan, norm
from faqe.circuits.local_program import Circuit, Parity, Wire

from .trials import Explore, Fork, Interval


def reference(c):
    # Small Gaussian integers stay exactly representable in these fixtures.
    a = [0j] * (1 << c.n)
    a[0] = 1 + 0j
    for op in c.ops:
        bit = 1 << op.q
        if isinstance(op, Wire):
            for x in range(len(a)):
                if not x & bit:
                    p, q = a[x], a[x | bit]
                    a[x], a[x | bit] = (
                        op.a * p - op.b.conjugate() * q,
                        op.b * p + op.a.conjugate() * q,
                    )
        else:
            for x in range(len(a)):
                odd = ((x >> op.q) ^ (x >> op.other)) & 1
                a[x] *= op.d.conjugate() if odd else op.d
    m = [0] * len(a)
    for x, v in enumerate(a):
        y = sum(((x >> i) & 1) << q for i, q in enumerate(c.measure))
        assert abs(v) < 2**50 and v.real.is_integer() and v.imag.is_integer()
        m[y] = int(v.real) ** 2 + int(v.imag) ** 2
    return m


class Audit:
    def __init__(self):
        self.events = set()
        self.by = Counter()

    def __call__(self, *key):
        assert key not in self.events, key
        self.events.add(key)
        self.by[key[0]] += 1

    def verify(self, stats):
        assert all(
            self.by[a] == stats[b]
            for a, b in (("cell", "cells"), ("score", "calls"), ("path", "paths"))
        )


def random_circuit(rng, j):
    n = rng.randrange(1, 7)
    count = rng.randrange(1, 13)
    ops = []
    pool = [0, 1, -1, 1j, -1j, 1 + 1j, 2 - 1j, 3]
    for _ in range(count):
        q = rng.randrange(n)
        if n > 1 and rng.randrange(3) == 0:
            ops.append(Parity(q, (q + rng.randrange(1, n)) % n, rng.choice(pool[1:])))
        else:
            p, b = rng.choice(pool), rng.choice(pool)
            ops.append(Wire(q, p if p or b else 1, b))
    return Circuit(n, tuple(ops), tuple(rng.sample(range(n), n)), count)


def probabilities(c, ref, seed):
    same = None
    logs = []
    for limit in (0, 4, 65536):
        plan = Plan(c, cells=limit)
        assert plan.reserved <= limit
        obs = Audit()
        cursor = plan.cursor(obs)
        got = [0] * len(ref)
        for i in range(1 << len(plan.outputs)):
            cursor.seek(i ^ (i >> 1))
            amp = cursor.amplitude()
            got[cursor.word] = norm(amp)
        obs.verify(cursor.stats())
        assert sum(got) == plan.norm
        assert all(x * plan.norm == y * sum(ref) for x, y in zip(ref, got, strict=True))
        obs = Audit()
        out, s = plan.draw(
            seed, 17, budget=min(seed % 6, 1 << len(plan.outputs)), watch=obs
        )
        obs.verify(s)
        assert len(out) == 17 and all(ref[w] for w in out)
        assert s["cells"] <= limit and len(plan.outputs) + plan.h <= len(c.ops)
        if same is not None:
            assert same == out
        same = out
        logs.append(s)
    return logs


class Decisions(Explore):
    def randrange(self, n):
        return Interval(self, n)


def law(c, k, budget, compiler=Plan, decisions=Decisions):
    plan = compiler(c, cells=3)
    ref = reference(c)
    weights = [min(x << c.n, 8 * sum(ref)) for x in ref]
    choices = decisions()
    probs = Counter()
    todo = [((), Fraction(1))]
    leaves = 0
    while todo:
        choices.path, p = todo.pop()
        choices.at = 0
        try:
            values, _ = plan.draw(0, k, budget=budget, rng=choices)
        except Fork as ex:
            todo.extend((choices.path + (value,), p * q) for value, q in ex.args[0])
        else:
            assert choices.at == len(choices.path)
            probs[tuple(values)] += p
            leaves += 1
    assert sum(probs.values()) == 1
    for words in product(range(len(ref)), repeat=k):
        target = math.prod(Fraction(weights[w], sum(weights)) for w in words)
        assert probs[words] == target, (c, k, budget, words, target, probs[words])
    return dict(
        n=c.n,
        k=k,
        budget=budget,
        leaves=leaves,
        tuples=len(ref) ** k,
        clipped=sum((x << c.n) > 8 * sum(ref) for x in ref),
    )


def exact_laws(compiler=Plan, decisions=Decisions):
    rows = []
    for n, ops, k in [
        (2, (Wire(0, 1, 1), Wire(1, 2, -1), Parity(0, 1, 1 + 1j), Wire(0, 2, 1j)), 2),
        (4, (Wire(0, 1, 3), Wire(1, 1, 4)), 2),
        (5, (Wire(0, 1, 1), Wire(0, 1, -1)), 2),
        (3, (Wire(0, 1, 1j), Wire(1, 1, 1), Parity(0, 1, 1j), Wire(1, 1, -1)), 2),
    ]:
        c = Circuit(n, ops, tuple(reversed(range(n))), len(ops))
        size = 1 << len(Plan(c).outputs)
        for budget in range(size + 1):
            rows.append(law(c, k, budget, compiler, decisions))
    return rows


def last_word(n, limit):
    # The proposal order up to the last nonzero word consumes only shuffle
    # randomness. Derive that last word independently using a full test deck.
    size = 1 << n
    k = 100
    seed = 69823 + n
    budget = min(size - 1, 16 * (n + k), size // 3)
    rng = random.Random(seed)
    deck = list(range(size))
    for i in range(budget):
        j = rng.randrange(i, size)
        deck[i], deck[j] = deck[j], deck[i]
    target = deck[-1] ^ (deck[-1] >> 1)
    ops = [Wire(i, 1, 1) for i in range(n)]
    ops.extend(Wire(i, 1, 1 if (target >> i) & 1 else -1) for i in range(n))
    c = Circuit(n, tuple(ops), tuple(range(n)), len(ops))
    p = Plan(c, cells=limit)
    audit = Audit()
    out, stats = p.draw(seed, k, budget=budget, watch=audit)
    audit.verify(stats)
    assert out == [target] * k and stats["calls"] == size
    assert stats["paths"] == size << p.h and stats["cells"] <= limit
    return dict(n=n, limit=limit, target=target, remaining=p.h, **stats)
