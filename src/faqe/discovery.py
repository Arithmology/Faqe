"""Simulate the measured observable directly. Bit i has integer weight 2**i."""

from math import atan2, comb, hypot, pi, sin

import numpy as np


def _width(table):
    n = len(table).bit_length() - 1
    if n < 1 or len(table) != 1 << n:
        raise ValueError("Supply the full table of length 2**n, n >= 1")
    return n


def polynomial_learning(table, degree):
    """Fuse all finite differences of the phase into byte-parallel XORs."""
    n = _width(table)
    # Byte S ends at D_S f(0). For the highest residual degree this is
    # precisely the BV bit for any choice of the last variable in S.
    # A full butterfly also checks the degree promise on every entry.
    phase = int.from_bytes(bytes(table), "little")
    for j in range(n):
        step = 1 << j
        lower = int.from_bytes(
            (b"\x01" * step + bytes(step)) * (len(table) >> (j + 1)), "little"
        )
        phase ^= (phase & lower) << (8 * step)
    coefficients = phase.to_bytes(len(table), "little")
    terms = []
    i = coefficients.find(b"\x01")
    while i != -1:
        if i.bit_count() > degree:
            raise ValueError("Function exceeds the requested degree")
        terms.append(i)
        i = coefficients.find(b"\x01", i + 1)
    # Logical circuit budget, distinct from work in the fused simulation.
    queries = sum(comb(n, j) << j for j in range(min(n, degree)))
    return dict(terms=terms, phase_queries=queries, constant_reads=1)


def _simon_support(table):
    """Validate the promise and compile the uniform affine measurement law."""
    n = _width(table)
    try:
        period = table.index(table[0], 1)
    except ValueError:
        period = 0
    if not period:
        if len(set(table)) != len(table):
            raise ValueError("Non-Simon oracle")
    else:
        pivot = period & -period
        seen = set()
        for x, label in enumerate(table):
            if x & pivot:
                continue
            if label in seen or table[x ^ period] != label:
                raise ValueError("Expected two-to-one with a common XOR period")
            seen.add(label)
    return n, period


def _period(n, samples):
    """Solve the homogeneous system. Only rank n-1 needs substitution."""
    pivots = [0] * n
    rank = 0
    i = 0
    while rank < n - 1 and i < len(samples):
        x = int(samples[i])
        i += 1
        while x:
            j = x.bit_length() - 1
            if not pivots[j]:
                pivots[j] = x
                rank += 1
                break
            x ^= pivots[j]
    if rank != n - 1:
        return None
    free = pivots.index(0)
    candidate = 1 << free
    for j in range(free + 1, n):
        candidate |= ((pivots[j] & candidate).bit_count() & 1) << j
    # Once one direction remains, a single parity test suffices per row.
    for j in range(i, len(samples)):
        if (int(samples[j]) & candidate).bit_count() & 1:
            return 0
    return candidate


def _support_word(rank, pivot, period):
    # Insert the dependent bit at the lowest set position. Higher bits
    # alone determine its parity, so these words are in ascending order.
    low = rank & (pivot - 1)
    word = ((rank - low) << 1) | low
    return word | (pivot if (word & period).bit_count() & 1 else 0)


def simon(table, shots, seed):
    n, period = _simon_support(table)
    size = len(table) >> bool(period)
    # Use the same uniform variates as inverse-CDF sampling on the full law.
    rng = np.random.default_rng(seed)
    pivot = period & -period
    samples = []
    for start in range(0, shots, 512):
        ranks = (rng.random(min(512, shots - start)) * size).astype(np.int64)
        if not period:
            samples.extend(ranks.tolist())
        elif len(ranks) < 64:
            samples.extend(_support_word(i, pivot, period) for i in ranks.tolist())
        else:
            ranks += ranks - (ranks & (pivot - 1))
            ranks |= (np.bitwise_count(ranks & period).astype(np.int64) & 1) * pivot
            samples.extend(ranks.tolist())
    # The decoder only receives observed equations. Never return the
    # support parameter when the sample is underdetermined.
    candidate = _period(n, samples)
    if candidate and table[0] != table[candidate]:
        candidate = None
    return dict(period=candidate, samples=samples, oracle_queries=shots)


def _or_mask(table, n):
    """Each high half either copies the low half or is saturated."""
    data = bytes(table)
    if data[0]:
        raise ValueError("Empty pool must be negative")
    mask = 0
    for j in range(n):
        bit = 1 << j
        if data[bit]:
            if data.count(1, bit, 2 * bit) != bit:
                raise ValueError("Not a pooled OR table")
            mask |= bit
        elif data[bit : 2 * bit] != data[:bit]:
            raise ValueError("Not a pooled OR table")
    return mask


def _or_draw(active, u):
    """Inverse CDF of the exact OR phase spectrum without a Walsh vector."""
    k = active.bit_count()
    if not k:
        return 0
    # Every nonempty subset has mass 4 / 4**k. Subtract the width of
    # the zero bin in these units before expanding the ordinal.
    scale = 1 << (2 * k - 2)
    rank = int(u * scale) - scale + (1 << k)
    if rank <= 0:
        return 0
    draw = 0
    while rank:
        if rank & 1:
            draw |= active & -active
        active &= active - 1
        rank >>= 1
    return draw


def group_testing(table, shots, seed):
    """Sample OR phases on demand and restrict the pool after empty draws."""
    n = _width(table)
    mask = _or_mask(table, n)
    rng = np.random.default_rng(seed)
    remaining = pool = len(table) - 1
    used = checks = 0
    while used < shots:
        draw = _or_draw(mask & pool, rng.random())
        used += 1
        if draw:
            remaining &= ~draw
            pool = remaining
        else:
            pool = (pool & int(rng.integers(len(table)))) or remaining
            checks += 1
            if not table[pool]:
                pool = remaining
        checks += 1
        complete = not table[remaining]
        if complete:
            break
    return dict(
        items=[i for i in range(n) if not remaining >> i & 1],
        complete=complete,
        phase_queries=used,
        pool_checks=checks,
    )


def amplitude_estimation(amplitudes, good, bits):
    """Fold the two Grover eigenphases analytically into the QPE output."""
    _width(amplitudes)
    indices = set(good)
    if len(indices) != len(good) or (
        indices and (min(indices) < 0 or max(indices) >= len(amplitudes))
    ):
        raise ValueError("Good indices must be distinct and in range")
    a = hypot(*(amplitudes[i] for i in good))
    b = hypot(*(v for i, v in enumerate(amplitudes) if i not in indices))
    if not (a or b):
        raise ValueError("Zero state")
    size = 1 << bits
    middle = size // 2
    t = size * (atan2(a, b) / pi)
    # Sum the geometric series for each phase bin. Both eigenphases
    # give the same distribution after folding. Avoid 0/0 on the grid.
    offset = t - round(t)
    if abs(offset) < 1e-14:
        folded = [0.0] * (middle + 1)
        folded[round(t)] = 1.0
    else:
        numerator = sin(pi * offset) / size
        step = pi / size
        if size <= 32:
            folded = [(numerator / sin(step * (t - k))) ** 2 for k in range(middle + 1)]
            for k in range(1, middle):
                folded[k] += (numerator / sin(step * (t + k))) ** 2
        else:
            bins = np.arange(middle + 1)
            mass = (numerator / np.sin(step * (t - bins))) ** 2
            mass[1:-1] += (numerator / np.sin(step * (t + bins[1:-1]))) ** 2
            folded = mass.tolist()
    values = (np.sin((pi / size) * np.arange(middle + 1)) ** 2).tolist()
    return dict(
        estimate=values[folded.index(max(folded))],
        values=values,
        probabilities=folded,
        grover_steps=size - 1,
    )


def _response(children, weight):
    """Truncated return series of one reflecting star. See docs/DISCOVERY.md."""
    a = weight * children
    num = a.copy()
    num[1:] += a[:-1]
    num[0] += 1
    num[1] -= 1
    den = a
    den[1:] -= den[:-1]
    den[:2] += 1
    # Invert the causal series by doubling the known prefix. No dense
    # linear system or repeated time evolution of the descendant trees.
    inv = np.array([1.0 / den[0]])
    while len(inv) < len(den):
        m = len(inv)
        error = np.convolve(den[: 2 * m], inv)[m : 2 * m]
        inv = np.concatenate((inv, -np.convolve(error, inv)[:m]))
    return np.convolve(num, inv)[: len(den)].copy()


class _Walk:
    """One local decision DAG with ordered branches and unordered walk shapes."""

    def __init__(self, n, clauses, bits):
        self.n = n
        self.steps = 1 << bits
        self.weights = np.arange(self.steps, 0, -1, dtype=float) / self.steps**2
        # A pending clause disappears on its first true literal. A clause
        # still pending at its last variable rejects the branch immediately.
        self.satisfied = [[0, 0] for _ in range(n)]
        self.ends = [0] * (n + 1)
        for i, clause in enumerate(clauses):
            last = 0
            for literal in clause:
                v = abs(literal)
                if not 1 <= v <= n:
                    raise ValueError("Use signed variable numbers from 1 to n")
                self.satisfied[v - 1][literal > 0] |= 1 << i
                last = max(last, v)
            self.ends[last] |= 1 << i
        self.states = {}
        self.shapes = {}
        self.sizes = [1, 1]
        self.pairs = [None, None]
        self.root = self.build(0, (1 << len(clauses)) - 1)
        # G=1+2 sum_{k>=1} <root|W^k|root> z^k. A terminal star returns
        # with sign +1 if marked and -1 if rejected.
        self.series = {}
        self.probabilities = {}

    def build(self, depth, pending):
        if pending & self.ends[depth]:
            return (0,)
        if depth == self.n:
            return (1,)
        key = depth, pending
        if key in self.states:
            return self.states[key]
        zero, one = self.satisfied[depth]
        left = self.build(depth + 1, pending & ~zero)
        right = self.build(depth + 1, pending & ~one)
        a, b = left[0], right[0]
        pair = (a, b) if a <= b else (b, a)
        shape = self.shapes.get(pair)
        if shape is None:
            shape = self.shapes[pair] = len(self.sizes)
            self.sizes.append(1 + self.sizes[a] + self.sizes[b])
            self.pairs.append(pair)
        self.states[key] = (shape, left, right)
        return self.states[key]

    def response(self, shape, weight=1):
        if weight == 1 and shape in self.series:
            return self.series[shape]
        if shape < 2:
            result = np.full(self.steps, 2.0)
            result[0] = 1
            if not shape:
                result[1::2] = -2
        else:
            a, b = self.pairs[shape]
            result = _response(self.response(a) + self.response(b), weight)
        if weight == 1:
            self.series[shape] = result
        return result

    def probability(self, shape, depth):
        if shape < 2:
            return float(shape)
        # A two-step readout sees only the root reflection.
        if self.steps == 2:
            return 1 - 1 / (1 + 2 * depth)
        key = shape, depth
        if key not in self.probabilities:
            p = float(self.weights @ self.response(shape, depth))
            if not -1e-10 <= p <= 1 + 1e-10:
                raise ArithmeticError("Invalid walk probability")
            self.probabilities[key] = min(1.0, max(0.0, p))
        return self.probabilities[key]


def backtracking(n, clauses, bits):
    """Montanaro walk detector with deterministic probability-guided descent."""
    walk = _Walk(n, clauses, bits)
    node = walk.root
    probability = walk.probability(node[0], n)
    scores = []
    value = 0
    while node[0] >= 2:
        i = len(scores)
        weights = [walk.probability(child[0], n - i - 1) for child in node[1:]]
        scores.append(weights)
        # Equivalent subtrees can differ by roundoff. Prefer the zero branch on ties.
        side = int(weights[1] - weights[0] > 1e-12)
        value |= side << i
        node = node[1 + side]
    return dict(
        status="found" if node[0] else "unknown",
        assignment=value if node[0] else None,
        zero_phase_probability=probability,
        branches=scores,
        nodes=walk.sizes[walk.root[0]],
    )
