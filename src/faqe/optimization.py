"""Portable 64-lane parity sampling and graph decoding."""

import subprocess

import numpy as np

from .native import executable

MASK = (1 << 64) - 1


def _random(seed):
    while True:
        seed = (seed + 0x9E3779B97F4A7C15) & MASK
        x = seed
        x = ((x ^ (x >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        x = ((x ^ (x >> 27)) * 0x94D049BB133111EB) & MASK
        yield x ^ (x >> 31)


def _forest(n, edges):
    parent = list(range(n))

    def root(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    tree = [[] for _ in parent]
    chords = []
    for u, v, w in edges:
        a, b = root(u), root(v)
        if a == b:
            chords.append((u, v, w))
        else:
            parent[a] = b
            tree[u].append((v, w))
            tree[v].append((u, w))
    order = []
    depth = [0] * n
    sign = [False] * n
    weight = [0.0] * n
    parent = [-1] * n
    for r in range(n):
        if parent[r] != -1:
            continue
        parent[r] = r
        queue = [r]
        for u in queue:
            order.append(u)
            for v, w in tree[u]:
                if parent[v] < 0:
                    parent[v] = u
                    depth[v] = depth[u] + 1
                    sign[v] = sign[u] ^ (w > 0)
                    weight[v] = abs(w)
                    queue.append(v)
    lose, gain = [0.0] * n, [0.0] * n
    for u, v, w in chords:
        costs = lose if sign[u] ^ sign[v] == (w > 0) else gain
        while u != v:
            if depth[u] < depth[v]:
                u, v = v, u
            costs[u] += abs(w)
            u = parent[u]
    for v in order:
        b, c = gain[v], weight[v] + lose[v]
        noise = 0
        if b and weight[v] <= b + lose[v]:
            noise = 2 if b > c else 4 if b == c else 6 if 2 * b >= c else 0
        p = parent[v]
        yield v, p, MASK if sign[v] ^ sign[p] else 0, noise


def candidates(n, edges, seed, shots, *, native=False, method="parity"):
    """Match the Rust sampler's 64-lane stream, including tied edge shuffles."""
    if native:
        payload = (
            f"{n} {len(edges)}\n"
            + "".join(f"{u} {v} {w}\n" for u, v, w in edges)
            + f"{method} {seed} {shots} 0\n"
        )
        data = subprocess.run(
            [executable("baseline")],
            input=payload.encode(),
            stdout=subprocess.PIPE,
            check=True,
        ).stdout
        raw = data.split(b"\n", 1)[1]
    else:
        rng = _random(seed)
        edges = sorted(edges, key=lambda e: -abs(e[2]))
        ties = []
        i = 0
        while i < len(edges):
            j = i + 1
            while j < len(edges) and abs(edges[j][2]) == abs(edges[i][2]):
                j += 1
            if j > i + 1:
                ties.append((i, j))
            i = j
        blocks = np.empty(((shots + 63) // 64, n), dtype="<u8")
        for block, x in enumerate(blocks):
            if method == "random":
                x[:] = [next(rng) for _ in range(n)]
                continue
            for i, j in ties:
                for k in range(j - 1, i, -1):
                    h = i + ((next(rng) * (k - i + 1)) >> 64)
                    edges[h], edges[k] = edges[k], edges[h]
            if block == 0 or ties:
                gates = list(_forest(n, edges))
            for v, p, flip, noise in gates:
                if v == p:
                    x[v] = next(rng)
                    continue
                error = MASK if noise else 0
                for _ in range(noise):
                    error &= next(rng)
                x[v] = int(x[p]) ^ flip ^ error
        raw = blocks
    blocks = np.frombuffer(raw, dtype=np.uint8).reshape(-1, n, 8)
    return (
        np.unpackbits(blocks, bitorder="little", axis=2)
        .transpose(0, 2, 1)
        .reshape(-1, n)[:shots]
    )


def cuts(x, edges):
    values = np.zeros(len(x))
    for u, v, w in edges:
        values += (x[:, u] != x[:, v]) * w
    return values


def maxcut(n, edges, seed, shots, *, native=False):
    x = candidates(n, edges, seed, shots, native=native)
    scores = cuts(x, edges)
    i = int(scores.argmax())
    return dict(best=float(scores[i]), answer=x[i].tolist())


def independent_set(n, edges, seed):
    near = [set() for _ in range(n)]
    for u, v in edges:
        near[u].add(v)
        near[v].add(u)
    proposal = candidates(n, [(u, v, 1.0) for u, v in edges], seed, 1)[0]
    chosen = set()
    for take in (1, 0):
        for i, b in enumerate(proposal):
            if b == take and chosen.isdisjoint(near[i]):
                chosen.add(i)
    return dict(best=len(chosen), answer=sorted(chosen))
