"""Small, explicit-oracle quantum simulations. Bit i has integer weight 2**i."""

from itertools import combinations
from math import sqrt

import numpy as np

from .circuits.interference import affine


def _width(table):
    n = len(table).bit_length() - 1
    if n < 1 or len(table) != 1 << n:
        raise ValueError("Supply the full table of length 2**n, n >= 1")
    return n


def _walsh(values):
    """Unnormalized Hadamard transform. Keep the integer arithmetic exact."""
    a = np.array(values, dtype=np.int64, copy=True)
    stride = 1
    while stride < a.size:
        rows = a.reshape(-1, 2, stride)
        x, y = rows[:, 0], rows[:, 1]
        x[:], y[:] = x + y, x - y
        stride *= 2
    return a


def polynomial_learning(table, degree):
    """Learn a GF(2) polynomial via finite differences and phase kickback."""
    n = _width(table)
    indices = np.arange(len(table))
    residual = np.array(table, dtype=np.int64)
    terms = []
    queries = 0
    for d in range(min(n, degree), 0, -1):
        layer = set()
        for subset in combinations(range(n), d - 1):
            # Difference along the chosen axes. Repeated inputs are folded
            # out before the BV transform on the remaining axes.
            delta = residual.reshape((2,) * n)
            free = list(range(n))
            for j in subset:
                delta = np.bitwise_xor.reduce(delta, axis=n - 1 - j)
                free.remove(j)
            spectrum = _walsh(1 - 2 * delta.ravel())
            queries += 1 << (d - 1)
            peak = int(np.abs(spectrum).argmax())
            if abs(spectrum[peak]) != spectrum.size:
                raise ValueError("Function exceeds the requested degree")
            base = sum(1 << j for j in subset)
            layer.update(base | (1 << j) for b, j in enumerate(free) if peak >> b & 1)
        for mask in layer:
            residual ^= (indices & mask) == mask
        terms.extend(layer)
    if np.any(residual != residual[0]):
        raise ValueError("Inconsistent polynomial")
    if residual[0]:
        terms.append(0)
    return dict(terms=sorted(terms), phase_queries=queries, constant_reads=1)


def _simon_law(table):
    """Trace out the output register and transform its XOR autocorrelation."""
    n = _width(table)
    pairs = {}
    correlation = np.zeros(len(table), dtype=np.int64)
    correlation[0] = len(table)
    for x, label in enumerate(table):
        if label not in pairs:
            pairs[label] = x
        else:
            y = pairs[label]
            if y is None:
                raise ValueError("Non-Simon oracle")
            correlation[x ^ y] += 2
            pairs[label] = None
    if len(pairs) != len(table) and (
        2 * len(pairs) != len(table) or np.count_nonzero(correlation) != 2
    ):
        raise ValueError("Expected injective or two-to-one with a common XOR period")
    return n, _walsh(correlation) / (len(table) ** 2)


def _period(n, samples):
    _, basis = affine(((int(x), 0) for x in samples), set(range(n)))
    if not basis:
        return 0
    return basis[0] if len(basis) == 1 else None


def simon(table, shots, seed):
    n, law = _simon_law(table)
    samples = np.random.default_rng(seed).choice(len(table), shots, p=law)
    candidate = _period(n, samples)
    # A sampled nullspace may still have the wrong dimension.
    if candidate and table[0] != table[candidate]:
        candidate = None
    return dict(period=candidate, samples=samples.tolist(), oracle_queries=shots)


def group_testing(table, shots, seed):
    """Fourier-sample OR queries, restricting the pool after empty samples."""
    n = _width(table)
    rng = np.random.default_rng(seed)
    oracle = np.array(table, dtype=np.int64)
    if oracle[0]:
        raise ValueError("Empty pool must be negative")
    # Validate the OR promise. Each new high bit either leaves all entries
    # unchanged or saturates its entire half of the truth table.
    for j in range(n):
        half = 1 << j
        upper = oracle[half : 2 * half]
        if not upper.all() and not np.array_equal(upper, oracle[:half]):
            raise ValueError("Not a pooled OR table")
    masks = np.arange(len(table))
    remaining = len(table) - 1
    pool = remaining
    used = checks = 0
    while used < shots and remaining:
        spectrum = _walsh(1 - 2 * oracle[masks & pool])
        draw = int(rng.choice(len(table), p=(spectrum / len(table)) ** 2))
        used += 1
        if draw:
            remaining &= ~draw
            pool = remaining
        else:
            # Large ORs have most of their Fourier mass at zero.
            pool = (pool & int(rng.integers(len(table)))) or remaining
            checks += 1
            if not oracle[pool]:
                pool = remaining
        checks += 1
        if not oracle[remaining]:
            break
    found = (len(table) - 1) ^ remaining
    complete = not bool(oracle[remaining])
    return dict(
        items=[i for i in range(n) if found >> i & 1],
        complete=complete,
        phase_queries=used,
        pool_checks=checks,
    )


def amplitude_estimation(amplitudes, good, bits):
    """Canonical QAE on the two-dimensional invariant subspace of Grover's Q."""
    _width(amplitudes)
    if len(set(good)) != len(good) or any(j >= len(amplitudes) for j in good):
        raise ValueError("Good indices must be distinct and in range")
    a = np.array(amplitudes, dtype=float)
    scale = np.max(np.abs(a))
    if not scale:
        raise ValueError("Zero state")
    a /= scale
    active = np.zeros(len(a), bool)
    active[good] = True
    start = np.array([np.linalg.norm(a[~active]), np.linalg.norm(a[active])])
    start /= np.linalg.norm(start)
    grover = (2 * np.outer(start, start) - np.eye(2)) @ np.diag([1, -1])
    size = 1 << bits
    history = np.empty((size, 2))
    history[0] = start
    for k in range(1, size):
        history[k] = grover @ history[k - 1]
    phase = (np.abs(np.fft.fft(history, axis=0)) ** 2).sum(axis=1)
    phase /= phase.sum()
    folded = phase[: size // 2 + 1].copy()
    folded[1:-1] += phase[: size // 2 : -1]
    estimates = np.sin(np.pi * np.arange(len(folded)) / size) ** 2
    return dict(
        estimate=float(estimates[folded.argmax()]),
        values=estimates.tolist(),
        probabilities=folded.tolist(),
        grover_steps=size - 1,
    )


def _tree(n, clauses):
    # Assign low bits first. Test each clause only when its final bit binds.
    checks = [[] for _ in range(n + 1)]
    for clause in clauses:
        pos = neg = 0
        for literal in clause:
            if not 1 <= abs(literal) <= n:
                raise ValueError("Use signed variable numbers from 1 to n")
            bit = 1 << (abs(literal) - 1)
            if literal > 0:
                pos |= bit
            else:
                neg |= bit
        if not (pos & neg):
            checks[(pos | neg).bit_length()].append((pos | neg, neg))

    nodes = []

    def visit(depth, value):
        index = len(nodes)
        nodes.append(None)
        rejected = any(value & mask == bad for mask, bad in checks[depth])
        children = ()
        if not rejected and depth < n:
            children = (visit(depth + 1, value), visit(depth + 1, value | (1 << depth)))
        nodes[index] = (depth, value, children, not rejected and depth == n, len(nodes))
        return index

    visit(0, 0)
    return nodes


def _zero_phase(nodes, root, depth, steps):
    """Probability of the zero QPE bin of R_B R_A at a subtree root."""
    start, _, _, _, end = nodes[root]
    if end == root + 1:
        return float(nodes[root][3])
    # Each reflection has disjoint stars. Store its vectors once.
    stars = [[], []]
    leaves = [[], []]
    for i in range(root, end):
        d, _, children, marked, _ = nodes[i]
        parity = (d - start) % 2
        if children:
            stars[parity].append((i - root, children[0] - root, children[1] - root))
        elif not marked:
            leaves[parity].append(i - root)
    halves = []
    for group, tips in zip(stars, leaves, strict=True):
        indices = np.array(group, dtype=int).reshape(-1, 3)
        v = np.ones(indices.shape)
        if group and group[0][0] == 0:
            v[0, 1:] = sqrt(depth)
        v /= np.linalg.norm(v, axis=1, keepdims=True)
        halves.append((indices, v, np.array(tips, dtype=int)))
    state = np.zeros(end - root)
    state[0] = 1
    total = state.copy()
    for _ in range(steps - 1):
        for indices, v, tips in halves:
            block = state[indices]
            state[indices] = block - 2 * (block * v).sum(axis=1, keepdims=True) * v
            state[tips] *= -1
        total += state
    return float(total @ total / steps**2)


def backtracking(n, clauses, bits):
    """Montanaro walk detector with deterministic probability-guided descent."""
    nodes = _tree(n, clauses)
    steps = 1 << bits
    probability = _zero_phase(nodes, 0, n, steps)
    root = 0
    scores = []
    while nodes[root][2]:
        children = nodes[root][2]
        weights = [_zero_phase(nodes, j, n - nodes[j][0], steps) for j in children]
        scores.append(weights)
        root = children[int(weights[1] > weights[0])]
    _, value, _, marked, _ = nodes[root]
    return dict(
        status="found" if marked else "unknown",
        assignment=value if marked else None,
        zero_phase_probability=probability,
        branches=scores,
        nodes=len(nodes),
    )
