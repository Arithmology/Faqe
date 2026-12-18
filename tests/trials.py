"""Finite tests, with exact branching through the production sampler for tiny cases."""

import math
from collections import Counter
from fractions import Fraction as F
from itertools import product
from types import SimpleNamespace
from unittest.mock import patch

from faqe.circuits import exact


class Fork(Exception):
    pass


class Explore:
    """Supply one branch of each random decision at its exact rational probability."""

    def take(self, choices):
        if self.at == len(self.path):
            raise Fork(choices)
        x = self.path[self.at]
        self.at += 1
        return x

    def threshold(self, n, d):
        if not n or n == d:
            return bool(n)
        assert 0 < n < d
        return self.take([(True, F(n, d)), (False, F(d - n, d))])

    def index(self, limit):
        return self.take([(i, F(1, limit)) for i in range(limit)])

    def rng(self, seed):
        return SimpleNamespace(
            getrandbits=lambda n: self.index(1 << n),
            randrange=self.index if seed == 0 else lambda d: Interval(self, d),
        )

    def enumerate(self, scores, k, budget):
        law = Counter()
        queue = [((), F(1))]
        leaves = 0
        with (
            patch.object(exact, "random", SimpleNamespace(Random=self.rng)),
            patch.object(exact, "coin", lambda rng, n, d: self.threshold(n, d)),
        ):
            while queue:
                self.path, prob = queue.pop()
                self.at = 0
                seen = set()

                def score(w):
                    assert 0 <= w < len(scores) and w not in seen
                    seen.add(w)
                    return scores[w]

                try:
                    outputs, stats = exact.sample(score, len(scores), 0, k, budget)
                except Fork as fx:
                    queue.extend(
                        (self.path + (choice,), prob * p) for choice, p in fx.args[0]
                    )
                else:
                    assert self.at == len(self.path) and len(seen) == stats["calls"]
                    law[tuple(outputs)] += prob
                    leaves += 1
        assert sum(law.values()) == 1
        weights = [min(8, p) for p in scores]
        for words in product(range(len(scores)), repeat=k):
            target = math.prod(F(weights[w], sum(weights)) for w in words)
            assert law[words] == target, (words, law[words], target)
        return dict(
            scores=list(scores),
            outputs=k,
            budget=budget,
            paths=leaves,
            tuples=len(scores) ** k,
        )


class Interval:
    # Preserve the conditional distribution across two comparisons of one roll.
    def __init__(self, x, d):
        self.x = x
        self.lo = 0
        self.hi = d

    def __lt__(self, t):
        cut = min(self.hi, max(self.lo, t))
        if self.x.threshold(cut - self.lo, self.hi - self.lo):
            self.hi = cut
            return True
        self.lo = cut
        return False
