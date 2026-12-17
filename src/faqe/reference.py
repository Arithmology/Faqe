"""Classical reference algorithms for the archived optimization instances."""

import numpy as np


def exact_cut(n, edges, max_width=22):
    """Eliminate the minimum-degree vertex, retaining argmax backpointers."""
    near = {v: set() for v in range(n)}
    factors = []
    for u, v, w in edges:
        near[u].add(v)
        near[v].add(u)
        factors.append((tuple(sorted((u, v))), np.array([[0.0, w], [w, 0.0]])))
    history = []
    while near:
        x = min(
            near,
            key=lambda v: (len(near[v]), sum(len(near[v] - near[j]) for j in near[v])),
        )
        neighbors = near.pop(x)
        if len(neighbors) > max_width:
            raise ValueError("Reference graph exceeds configured elimination width")
        for j in neighbors:
            near[j].remove(x)
            near[j].update(neighbors - {j})
        rest = tuple(sorted(neighbors))
        axes = (x,) + rest
        scores = np.zeros((2,) * len(axes))
        keep = []
        for scope, table in factors:
            if x not in scope:
                keep.append((scope, table))
                continue
            scores += np.moveaxis(table, scope.index(x), 0).reshape(
                tuple(2 if i in scope else 1 for i in axes)
            )
        history.append((x, rest, scores[1] > scores[0]))
        if rest:
            keep.append((rest, np.maximum(scores[0], scores[1])))
        factors = keep
    bits = [0] * n
    for x, rest, choices in reversed(history):
        bits[x] = int(choices[tuple(bits[i] for i in rest)])
    return sum(w for u, v, w in edges if bits[u] != bits[v]), bits


def exact_knapsack(v, w, b):
    from scipy.optimize import Bounds, LinearConstraint, milp

    sol = milp(
        -v,
        integrality=1,
        bounds=Bounds(0, 1),
        constraints=LinearConstraint(w, ub=b),
        options={"mip_rel_gap": 0.0},
    )
    if not sol.success:
        raise ArithmeticError(sol.message)
    x = np.rint(sol.x).astype(int)
    if np.any(w @ x > b) or abs(float(v @ x) + sol.fun) > 1e-6:
        raise ArithmeticError("Invalid integer solution")
    return int(v @ x), x.tolist()
