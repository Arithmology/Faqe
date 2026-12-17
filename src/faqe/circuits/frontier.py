"""A contraction tree memoizes only at a strict drop in its output dependency mask."""

import json
from functools import lru_cache
from pathlib import Path

import numpy as np

from .plan import layout


@lru_cache(maxsize=6)
def design(n, edges, labels):
    tree = json.loads(Path(__file__).with_name(f"path{n}.json").read_text())
    steps, axes, *_ = layout(edges, tree, [])
    # The final binary contraction is an edge of the undirected tree.
    graph = [set() for _ in axes[:-1]]
    for a, b, v, _ in steps:
        for i, j in [(a, b)] if v == len(graph) else [(a, v), (b, v)]:
            graph[i].add(j)
            graph[j].add(i)

    @lru_cache(None)
    def side(x, y):
        if x < len(edges):
            return frozenset(edges[x]), (1 << labels[x] if labels[x] >= 0 else 0), 0
        left, right = [side(z, x) for z in sorted(graph[x] - {y})]
        mask = left[1] | right[1]
        stored = sum(
            t[2]
            + (
                (1 << (len(t[0]) + t[1].bit_count()))
                if t[1] != mask and z >= len(edges)
                else 0
            )
            for t, z in zip((left, right), sorted(graph[x] - {y}), strict=True)
        )
        return left[0] ^ right[0], mask, stored

    universe = (1 << n) - 1

    def cost(x):
        sides = [(z, *side(z, x)) for z in graph[x]]
        slots = sum(
            amount
            + (
                (1 << (len(ax) + mask.bit_count()))
                if mask != universe and z >= len(edges)
                else 0
            )
            for z, ax, mask, amount in sides
        )
        width = len(set.union(set(), *(a for z, a, m, s in sides)))
        return slots, width, x

    bound, width, root = min(cost(x) for x in range(len(edges), len(graph)))
    nodes = {}

    def emit(x, parent, outer):
        if x < len(edges):
            return
        children = tuple(sorted(graph[x] - {parent}))
        a, b = [side(z, x) for z in children]
        mask = a[1] | b[1]
        assert a[1] & b[1] == 0
        for z in children:
            emit(z, x, mask)
        axes_a, axes_b = sorted(a[0]), sorted(b[0])
        common = sorted(a[0] & b[0])
        ix = tuple(tuple(group.index(k) for k in common) for group in (axes_a, axes_b))
        order = [k for k in axes_a + axes_b if k not in common]
        perm = tuple(order.index(k) for k in sorted(order))
        nodes[x] = (children, mask, mask != outer, ix, perm, len(order))

    branches = tuple(sorted(graph[root]))
    ports = [sorted(side(z, root)[0]) for z in branches]
    loop = sorted(set.union(set(), *ports))
    assert len(loop) == width and sum(map(len, ports)) == 2 * width
    assert sum(side(z, root)[1] for z in branches) == universe
    for z in branches:
        emit(z, root, universe)
    assert bound == sum(
        1 << (w + m.bit_count()) for _, m, keep, _, _, w in nodes.values() if keep
    )
    signature = (
        ",".join("".join(chr(97 + loop.index(k)) for k in group) for group in ports)
        + "->"
    )
    side.cache_clear()
    return bound, width, root, nodes, branches, signature


def plan(n, ts):
    return design(n, tuple(tuple(a) for a, t, q in ts), tuple(q for a, t, q in ts))


class Tree:
    def __init__(self, n, ts, cap=128 << 20, watch=None):
        self.n = n
        b, w, self.root, self.nodes, self.branches, self.signature = plan(n, ts)
        self.bound = 16 * b
        if self.bound > cap or w > 26:
            raise ValueError("Tree exceeds fixed budget")
        self.watch = watch
        self.leaves = []
        for a, t, q in ts:
            p = tuple(a.index(k) for k in sorted(a))
            vals = (t,) if q < 0 else t
            self.leaves.append(
                (
                    q,
                    tuple(
                        np.asarray(v, dtype=np.complex128).transpose(p) for v in vals
                    ),
                )
            )
        self.saved = {}
        self.bytes = 0
        self.builds = 0
        self.calls = 0

    def value(self, x, w):
        if x < len(self.leaves):
            q, rows = self.leaves[x]
            return rows[(w >> q) & 1] if q >= 0 else rows[0]
        children, m, keep, axes, perm, _ = self.nodes[x]
        key = x, w & m
        if keep and key in self.saved:
            return self.saved[key]
        if self.watch:
            self.watch(*key)
        a, b = children
        v = np.tensordot(self.value(a, w), self.value(b, w), axes=axes).transpose(perm)
        self.builds += 1
        if keep:
            self.saved[key] = v
            self.bytes += v.nbytes
            assert self.bytes <= self.bound
        return v

    def __call__(self, w):
        if self.watch:
            self.watch(self.root, w)
        self.calls += 1
        return abs(
            np.einsum(
                self.signature,
                *(self.value(x, w) for x in self.branches),
                optimize=False,
            ).item()
        ) ** 2 * (1 << self.n)
