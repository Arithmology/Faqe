"""Check a FAQE answer or verdict. Needs only Python and runs no FAQE code.

python verification/proof.py request.json answer.json
python verification/proof.py claim.json verdict.json
"""

import json
import sys
from decimal import Decimal, localcontext
from fractions import Fraction
from pathlib import Path

PI = Decimal("3.14159265358979323846264338327950288419716939937510582097494")


def hint(answer):
    """The proof only makes a check quick. A wrong one cannot make it pass."""
    if answer.get("proof") is None:
        raise ValueError("this answer carries no proof")
    return answer["proof"]


def places(order, n):
    if sorted(order) != list(range(n)):
        raise ValueError("the order must name every vertex once")
    return {v: i for i, v in enumerate(order)}


def distinct(values, size):
    if len({*values}) != len(values) or not {*values} <= {*range(size)}:
        raise ValueError(f"the answer must list different numbers below {size}")
    return values


def largest(n, edges, order, gain=0):
    """The largest total of any choice of vertices, eliminating them in this order.

    A chosen vertex adds gain. An edge (u, v, one, both) adds one if exactly one of its
    ends is chosen and both if both are. Before a vertex goes, take every choice for the
    vertices it still touches and keep the better of choosing it or not. Each edge counts
    once, when its first end goes. Any order gives the same result, but a poor one takes
    far longer.
    """
    turn = places(order, n)
    near = [{} for _ in range(n)]
    for u, v, one, both in edges:
        u, v = sorted((u, v), key=turn.get)
        a, b = near[u].get(v, (0, 0))
        near[u][v] = a + one, b + both
    tables = [[] for _ in range(n)]
    total = 0
    for v in order:
        # In every list, bit j of an index says whether stay[j] is chosen.
        touched = {u for scope, _ in tables[v] for u in scope} | {*near[v]}
        stay = sorted(touched - {v}, key=turn.get)
        without, chosen = [0], [gain + sum(one for one, _ in near[v].values())]
        for u in stay:
            one, both = near[v].get(u, (0, 0))
            without += [t + one for t in without]
            chosen += [t + both - one for t in chosen]
        for scope, best in tables[v]:
            # The first vertex of a table's scope is v, so v has the lowest index bit.
            at = [0]
            for u in stay:
                bit = 1 << scope.index(u) if u in scope else 0
                at += [i + bit for i in at]
            without = [t + best[i] for t, i in zip(without, at)]
            chosen = [t + best[i + 1] for t, i in zip(chosen, at)]
        tables[v] = None
        best = list(map(max, without, chosen))
        if stay:
            tables[stay[0]].append(([*stay], best))
        else:
            total += best[0]
    return total


def larger(n, edges, order, size):
    """Whether some independent set has more than size vertices.

    An independent set has at most one vertex in each clique. So take size cliques out of
    the vertices. A larger set needs one of those left over. Try each of them in turn, which
    rules out its neighbors and leaves one vertex less to find. Any order gives the same
    result, but a poor one takes far longer.
    """
    turn = places(order, n)
    # Bit j of near[i] says whether an edge joins the vertices in places i and j.
    near = [0] * n
    for u, v in edges:
        near[turn[u]] |= 1 << turn[v]
        near[turn[v]] |= 1 << turn[u]
    stack = [((1 << n) - 1, size)]
    while stack:
        free, size = stack.pop()
        rest = free
        for _ in range(size):
            clique = rest
            while clique:
                first = clique & -clique
                rest ^= first
                clique = (clique ^ first) & near[first.bit_length() - 1]
        if rest and size == 0:
            return True
        while rest:
            i = rest.bit_length() - 1
            rest ^= 1 << i
            free ^= 1 << i
            stack.append((free & ~near[i], size - 1))
    return False


def exact_weights(request):
    # FAQE reads every weight as a binary64 number.
    return [Fraction(float(w)) for _, _, w in request["edges"]]


def rounding(request):
    """The most that a rounded sum of weights may be off. Everything else here is exact."""
    if request["task"] != "maxcut":
        return 0
    return sum(map(abs, exact_weights(request))) / 10**9


def cut_value(request, x):
    if len(x) != request["n"] or not {*x} <= {0, 1}:
        raise ValueError("the answer must give every vertex side 0 or 1")
    edges = zip(request["edges"], exact_weights(request))
    return sum((w for (u, v, _), w in edges if x[u] != x[v]), Fraction(0))


def maxcut(request, answer):
    order = hint(answer)["elimination_order"]
    cut = cut_value(request, answer["answer"])
    if not abs(answer["best"] - cut) <= rounding(request):
        raise ValueError(f"the answer weighs {float(cut)}, not {answer['best']}")
    # A binary64 number is an integer over a power of two, so all weights share the largest
    # of those powers. In that unit every weight is an integer.
    weights = exact_weights(request)
    unit = max((w.denominator for w in weights), default=1)
    edges = [
        (u, v, int(w * unit), 0) for (u, v, _), w in zip(request["edges"], weights)
    ]
    if cut * unit != largest(request["n"], edges, order):
        raise ValueError("a larger cut exists")
    return f"No cut weighs more than {float(cut)}."


def set_value(request, vertices):
    chosen = {*distinct(vertices, request["n"])}
    if any(u in chosen and v in chosen for u, v in request["edges"]):
        raise ValueError("an edge joins two vertices of the answer")
    return len(chosen)


def independent_set(request, answer):
    n, proof = request["n"], hint(answer)
    size = set_value(request, answer["answer"])
    if answer["best"] != size:
        raise ValueError(f"the answer has {size} vertices, not {answer['best']}")
    if "search_order" in proof:
        more = larger(n, request["edges"], proof["search_order"], size)
    else:
        # Take one off for every edge inside a choice. Dropping an end of each such edge then
        # costs nothing, so the largest total is the size of the largest independent set.
        edges = [(u, v, 0, -1) for u, v in request["edges"]]
        more = size != largest(n, edges, proof["elimination_order"], gain=1)
    if more:
        raise ValueError("a larger independent set exists")
    return f"No independent set has more than {size} vertices."


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def pack_value(request, x):
    if len(x) != len(request["values"]) or not {*x} <= {0, 1}:
        raise ValueError("the answer must take every item 0 or 1 times")
    if any(dot(x, w) > c for w, c in zip(request["weights"], request["capacity"])):
        raise ValueError("the items do not fit")
    return dot(x, request["values"])


def knapsack(request, answer):
    prices = hint(answer)["prices"]
    values, weights, capacity = (request[k] for k in ("values", "weights", "capacity"))
    best = pack_value(request, answer["answer"])
    if best != answer["best"]:
        raise ValueError(f"the items are worth {best}, not {answer['best']}")
    if len(prices) != len(capacity) or not all(0 <= p < float("inf") for p in prices):
        raise ValueError("every resource needs a price of zero or more")
    # Sell every resource at its price. An item then gains its value minus the price of what
    # it uses, and no packing is worth more than the price of all capacity plus the positive
    # gains. Try every packing, but give up on a choice once this bound rules out a better
    # one. Any prices give the same result, but poor ones take far longer.
    unit = 2**60
    prices = [int(Fraction(p) * unit) for p in prices]
    items = []
    for value, cost in zip(values, zip(*weights)):
        if all(a <= b for a, b in zip(cost, capacity)):
            items.append((value * unit - dot(prices, cost), cost))
    items.sort(key=lambda item: -abs(item[0]))
    better = (best + 1) * unit
    bound = dot(prices, capacity) + sum(max(gain, 0) for gain, _ in items)
    stack = [(0, bound, capacity)]
    while stack:
        k, bound, left = stack.pop()
        if bound < better:
            continue
        if k == len(items):
            # The bound still counts the price of what is left over.
            if bound - dot(prices, left) >= better:
                raise ValueError("a better packing exists")
            continue
        gain, cost = items[k]
        stack.append((k + 1, bound - max(gain, 0), left))
        left = [a - b for a, b in zip(left, cost)]
        if min(left) >= 0:
            stack.append((k + 1, bound + min(gain, 0), left))
    return f"No packing is worth more than {best}."


def backtracking(request, answer):
    size = 2 ** request["n"]
    # The variables that each clause wants true, and those it wants false.
    clauses = [
        [
            sum({1 << abs(v) - 1 for v in clause if (v > 0) == side})
            for side in (True, False)
        ]
        for clause in request["clauses"]
    ]

    def works(x):
        return all(x & yes or ~x & no for yes, no in clauses)

    if answer["status"] == "found":
        if not works(*distinct([answer["assignment"]], size)):
            raise ValueError("the assignment breaks a clause")
        return "The assignment satisfies every clause."
    if answer["status"] != "none":
        raise ValueError("the answer leaves the question open")
    if any(map(works, range(size))):
        raise ValueError("some assignment satisfies every clause")
    return "No assignment satisfies every clause."


def polynomial_learning(request, answer):
    table = request["table"]
    terms = distinct(answer["terms"], len(table))
    for x, value in enumerate(table):
        # A term is the set of its variables. It counts where all of them are one.
        if sum(x & term == term for term in terms) % 2 != value:
            raise ValueError(f"the polynomial is wrong at {x}")
    return "The polynomial gives the whole table, and no other one does."


def simon(request, answer):
    table = request["table"]
    if answer["period"] is None:
        raise ValueError("the samples left the period open")
    (period,) = distinct([answer["period"]], len(table))
    if any(table[x ^ period] != value for x, value in enumerate(table)):
        raise ValueError("the table does not have this period")
    if len({*table}) != len(table) // (2 if period else 1):
        raise ValueError("the table has another period")
    if period == 0:
        return "No two inputs give equal values."
    return f"Two inputs give equal values exactly when their XOR is {period}."


def group_testing(request, answer):
    table = request["table"]
    if not answer["complete"]:
        raise ValueError("the search stopped before it found every item")
    items = distinct(answer["items"], len(table).bit_length() - 1)
    positive = sum(1 << i for i in items)
    if any(value != (x & positive > 0) for x, value in enumerate(table)):
        raise ValueError("the table has other positive items")
    return f"The positive items are {items} and no others."


def cos(x):
    """Cosine to 40 digits, from its power series after taking off whole turns."""
    x %= 2 * PI
    total = term = Decimal(1)
    k = 0
    while abs(term) > Decimal("1e-45"):
        k += 2
        term *= -x * x / (k * (k - 1))
        total += term
    return total


def spin(request, answer):
    n, times = request.get("n", 32), request["times"]
    values, bound = answer["magnetization"], answer["error_bound"]
    if len(values) != len(times):
        raise ValueError("every time needs one value")
    # The mean over all momenta. A momentum and its mirror image add the same.
    exact = [Decimal(0)] * len(times)
    for j in range(n // 2):
        c = cos(PI * (2 * j + 1) / n)
        x, y = (Decimal("0.4") - 2 * c) ** 2, 4 - 4 * c * c
        rate = 2 * (x + y).sqrt()
        for i, t in enumerate(times):
            exact[i] += (x + y * cos(rate * Decimal(t))) / (x + y) / (n // 2)
    error = max(abs(Decimal(v) - e) for v, e in zip(values, exact))
    if error > bound:
        raise ValueError(f"a value is off by {error:.2g}, more than {bound:.2g}")
    return f"No value is off by more than {bound:.2g}."


def amplitude_estimation(request, answer):
    bits, bound = request.get("bits", 5), answer["error_bound"]
    size = 2**bits
    squares = [Fraction(a) ** 2 for a in request["amplitudes"]]
    p = sum(squares[i] for i in request["good"]) / sum(squares)
    p = Decimal(p.numerator) / p.denominator
    # p is the squared sine of an angle. Double the angle until it has grown by size.
    wave = p
    for _ in range(bits):
        wave = 4 * wave * (1 - wave)
    exact = []
    for k in range(size // 2 + 1):
        v = (1 - cos(2 * PI * k / size)) / 2
        if abs(p - v) < Decimal("1e-40"):
            exact.append((v, Decimal(1)))
            continue
        # Both readings k and size - k mean v, except that the ends have only one.
        ways = 2 if 0 < k < size // 2 else 1
        exact.append((v, ways * wave * (p + v - 2 * p * v) / (size * (p - v)) ** 2))
    given = [*zip(answer["values"], answer["probabilities"])]
    slack = Decimal("1e-9")
    if len(given) != len(exact) or any(
        abs(Decimal(a) - b) > slack
        for row, pair in zip(given, exact)
        for a, b in zip(row, pair)
    ):
        raise ValueError("the distribution is wrong")
    chance = dict(given).get(answer["estimate"], 0)
    if chance < max(q for _, q in given):
        raise ValueError("the estimate is not the most likely value")
    if abs(Decimal(answer["estimate"]) - p) > bound:
        raise ValueError(f"the exact probability is {p:.6g}")
    return f"The estimate is within {bound:.2g} of the exact probability {p:.6g}."


CHECKS = dict(
    maxcut=maxcut,
    independent_set=independent_set,
    knapsack=knapsack,
    backtracking=backtracking,
    polynomial_learning=polynomial_learning,
    simon=simon,
    group_testing=group_testing,
    spin=spin,
    amplitude_estimation=amplitude_estimation,
)


VALUES = dict(maxcut=cut_value, independent_set=set_value, knapsack=pack_value)


def judge(request, claim, ruling):
    """Reach the verdict again from the claim, FAQE's answer and its proof."""
    value, slack = VALUES[request["task"]], rounding(request)
    best = value(request, ruling["answer"])
    if not abs(ruling["best"] - best) <= slack:
        raise ValueError(f"FAQE's answer is not worth {ruling['best']}")
    limit = ""
    if ruling["proof"] is not None:
        limit = " " + CHECKS[request["task"]](request, ruling)
    claimed, broken = claim.get("value"), None
    if claim.get("answer") is not None:
        try:
            found = value(request, claim["answer"])
            if claimed is None:
                claimed = found
            elif not abs(claimed - found) <= slack:
                broken = "its answer is not worth what it says"
        except ValueError as error:
            broken = error
    ahead = 0 if broken else Fraction(claimed) - best
    if broken:
        verdict, words = "invalid", f"The claim is invalid: {broken}."
    elif ahead < -slack:
        verdict, words = "beaten", "The claim is beaten by FAQE's answer."
    elif not limit:
        raise ValueError("nothing rules out a better answer than the claim")
    elif ahead > slack:
        verdict, words = "impossible", "The claim is impossible."
    else:
        verdict, words = "best_possible", "The claim is the best possible."
    if ruling["verdict"] != verdict:
        raise ValueError(f"the claim is {verdict}, not {ruling['verdict']}")
    return words + limit


def check(request, answer):
    """Return what the answer proves, in words. Raise ValueError if it does not hold.

    The request must be one that FAQE accepts, or one with a claim and the verdict on it.
    """
    if "claim" in request:
        return judge(request["request"], request["claim"], answer)
    if request["task"] not in CHECKS:
        raise ValueError(f"{request['task']} answers cannot be checked")
    with localcontext() as context:
        context.prec = 50
        return CHECKS[request["task"]](request, answer)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    try:
        files = [json.loads(Path(name).read_text()) for name in sys.argv[1:]]
        print("Proven.", check(*files))
    except ValueError as error:
        raise SystemExit(f"Not proven: {error}")
    except (LookupError, TypeError, AttributeError, ArithmeticError):
        raise SystemExit("Not proven: these files are not a request and its answer")
