"""Check that no cut beats a FAQE answer. Needs only Python and runs no FAQE code.

python verification/proof.py request.json answer.json
"""

import json
import sys
from pathlib import Path


def largest(n, edges, order):
    """The weight of the largest cut, found by eliminating the vertices in this order.

    Before a vertex goes, take every choice of sides for the vertices it still touches
    and keep the better of its own two sides. Each edge counts once, when its first end
    goes. Any order gives the same result, but a poor one takes far longer.
    """
    if sorted(order) != list(range(n)):
        raise ValueError("the order must name every vertex once")
    turn = {v: i for i, v in enumerate(order)}
    near = [{} for _ in range(n)]
    for u, v, w in edges:
        u, v = sorted((u, v), key=turn.get)
        near[u][v] = near[u].get(v, 0) + w
    tables = [[] for _ in range(n)]
    total = 0
    for v in order:
        # In every list, bit j of an index is the side of stay[j].
        touched = {u for scope, _ in tables[v] for u in scope} | {*near[v]}
        stay = sorted(touched - {v}, key=turn.get)
        zero, one = [0], [sum(near[v].values())]
        for u in stay:
            w = near[v].get(u, 0)
            zero += [t + w for t in zero]
            one += [t - w for t in one]
        for scope, best in tables[v]:
            # The first vertex of a table's scope is v, so v has the lowest index bit.
            at = [0]
            for u in stay:
                bit = 1 << scope.index(u) if u in scope else 0
                at += [i + bit for i in at]
            zero = [t + best[i] for t, i in zip(zero, at)]
            one = [t + best[i + 1] for t, i in zip(one, at)]
        tables[v] = None
        best = list(map(max, zero, one))
        if stay:
            tables[stay[0]].append(([*stay], best))
        else:
            total += best[0]
    return total


def exact(edges):
    """The weights as integers, and how many of them make one. Every sum is then exact.

    A binary64 weight is an integer over a power of two, so all of them share the largest.
    """
    ratios = [float(w).as_integer_ratio() for _, _, w in edges]
    unit = max((d for _, d in ratios), default=1)
    return [(u, v, a * (unit // d)) for (u, v, _), (a, d) in zip(edges, ratios)], unit


def weight(edges, x):
    return sum(w for u, v, w in edges if x[u] != x[v])


def check(request, answer):
    """Return the weight of the answer after checking that no cut weighs more."""
    x, proof = answer["answer"], answer.get("proof")
    if proof is None:
        raise ValueError("this answer carries no proof")
    if len(x) != request["n"] or not {*x} <= {0, 1}:
        raise ValueError("the answer must give every vertex side 0 or 1")
    edges, unit = exact(request["edges"])
    cut = weight(edges, x)
    # FAQE reports a rounded sum. Everything else here is exact.
    slack = 1e-9 * (sum(abs(w) for _, _, w in edges) / unit)
    if abs(answer["best"] - cut / unit) > slack:
        raise ValueError(f"the answer weighs {cut / unit}, not {answer['best']}")
    if cut != largest(request["n"], edges, proof["elimination_order"]):
        raise ValueError("a larger cut exists")
    return cut / unit


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    try:
        files = [json.loads(Path(name).read_text()) for name in sys.argv[1:]]
        print(f"Proven. No cut weighs more than {check(*files)}.")
    except ValueError as error:
        raise SystemExit(f"Not proven: {error}")
