"""The independent proof checker against every possible cut."""

import random
from fractions import Fraction
from itertools import product

import pytest

from verification.proof import check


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
        proof = dict(elimination_order=rng.sample(range(n), n))
        cuts = {
            x: sum(Fraction(w) for u, v, w in edges if x[u] != x[v])
            for x in product((0, 1), repeat=n)
        }
        for x, cut in cuts.items():
            answer = dict(best=float(cut), answer=x, proof=proof)
            if cut == max(cuts.values()):
                assert check(dict(n=n, edges=edges), answer) == float(cut)
            else:
                with pytest.raises(ValueError, match="larger cut"):
                    check(dict(n=n, edges=edges), answer)


@pytest.mark.parametrize(
    "change",
    [
        dict(proof=None),
        dict(proof=dict(elimination_order=[0, 1])),
        dict(proof=dict(elimination_order=[0, 1, 1])),
        dict(answer=[1, 0]),
        dict(answer=[2, 0, 2]),
        dict(answer=[1, 1, 1], best=0),
        dict(best=4),
    ],
)
def test_rejects(change):
    request = dict(n=3, edges=[[0, 1, 1], [1, 2, 2]])
    proof = dict(elimination_order=[0, 1, 2])
    answer = dict(best=3, answer=[1, 0, 1], proof=proof)
    assert check(request, answer) == 3
    with pytest.raises(ValueError):
        check(request, answer | change)
