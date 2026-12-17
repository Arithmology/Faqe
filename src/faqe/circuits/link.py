"""One bounded stream for each H2 output, with two small boundary transfers."""

import subprocess

import numpy as np

from ..native import executable
from .frontier import plan
from .pathstream import contract, join, offsets, words

# The last transfer on each side splits the same physical two-level bond.
# Every preceding transfer goes to the unique adjacent recipient of that bond.
LINKS = {
    24: ((329, 309), (320, 333), (540, 279), (551, 383), (428, 333)),
    28: (
        (498, 404),
        (368, 329),
        (404, 344),
        (392, 346),
        (378, 347),
        (516, 418),
        (371, 355),
        (598, 444),
        (616, 462),
        (625, 356),
        (399, 357),
        (374, 355),
    ),
}
BRIDGE = -2


def schedule(n, ts):
    _, _, _, tree, _, _ = plan(n, ts)
    axes = {j: sorted(a) for j, (a, t, q) in enumerate(ts)}
    dep = {j: 1 << q if q >= 0 else 0 for j, (a, t, q) in enumerate(ts)}
    parents = {}
    for x, (children, mask, *_) in tree.items():
        a, b = children
        parents[x] = children
        axes[x] = sorted(set(axes[a]) ^ set(axes[b]))
        dep[x] = mask

    def from_end(x, stop):
        if x == stop:
            return []
        y, z = sorted(parents[x], key=lambda z: dep[z].bit_count(), reverse=True)
        return from_end(y, stop) + [z]

    if n == 24:
        seq = [320, BRIDGE] + from_end(555, 320) + [551, 540]
    else:
        seq = (
            [371, BRIDGE, 368, 374, 378, 381, 383]
            + from_end(629, 384)
            + [625, 618, 598, 616]
        )
    edges = dict(LINKS[n])
    twin = [x for x in seq if x in edges and edges[x] == edges[seq[0]]]
    assert len(twin) == 2 and twin[0] == seq[0]
    bond = edges[seq[0]]
    axes[seq[0]] = [-1 if k == bond else k for k in axes[seq[0]]]
    axes[BRIDGE] = [-1, bond]
    split = []
    eff = dep.copy()
    # Nodes of each side merge disjoint subsets of the output digits.
    for x, h in LINKS[n]:
        if h == bond:
            continue
        (y,) = [j for j in seq if j != x and h in axes[j]]
        assert y in edges and list(edges).index(y) > list(edges).index(x)
        assert not eff[x] & eff[y]
        split.append((x, y, h))
        eff[y] |= eff[x]
    assert set(x for x in seq if dep.get(x, 0)) <= set(edges)
    assert (
        eff[twin[0]] | eff[twin[1]] == (1 << n) - 1 and not eff[twin[0]] & eff[twin[1]]
    )
    # Remove the link at the head of the stream, and put the unitaries
    # onto a shared two-level transform before any large state is built.
    needed = set()

    def visit(x):
        assert x not in needed
        needed.add(x)
        for k in parents.get(x, ()):
            visit(k)

    for x in seq:
        if x != BRIDGE:
            visit(x)
    assert set(range(len(ts))) <= needed
    # Every contracted subtree with the same mask as its parent is single use.
    # Cache only at a mask change. Split nodes are stored in their final basis.
    stored = {}
    for x in needed:
        if x not in parents:
            continue
        for y in parents[x]:
            if y in parents and dep[y] != dep[x]:
                stored[y] = dep[y]
    for x in seq:
        if x != BRIDGE and x not in edges:
            stored[x] = dep[x]
        if x in edges and dep[x] != eff[x]:
            stored[x] = dep[x]
    # The transfer and canonical remainder are a single cached result.
    reserve = sum(8 << (len(axes[x]) + m.bit_count()) for x, m in stored.items())
    reserve += sum((32 + (8 << len(axes[x]))) << eff[x].bit_count() for x in edges)
    return seq, axes, parents, dep, stored, edges, eff, twin, reserve


def lower(seq, ax):
    active = set(ax[seq[0]])
    slots = {h: i for i, h in enumerate(sorted(active))}
    start = [slots[h] for h in ax[seq[0]]]
    width = len(active)
    order = {}
    maps = []
    for x in seq[1:-1]:
        inp = [h for h in ax[x] if h in active]
        out = [h for h in ax[x] if h not in active]
        ri = [slots[h] for h in inp]
        active.difference_update(inp)
        ext = sorted(slots[h] for h in active)
        width = max(width, len(ext) + len(out))
        ro = sorted(set(range(width)) - set(ext))[: len(out)]
        for k, h in zip(ro, out, strict=True):
            slots[h] = k
        active.update(out)
        order[x] = inp + out
        maps.append((ri, ro, ext))
    assert active == set(ax[seq[-1]])
    end = [slots[h] for h in ax[seq[-1]]]
    assert width <= 23
    header = bytearray(
        words(len(maps), len(start), len(end), width)
        + offsets(start).tobytes()
        + offsets(end).tobytes()
    )
    header += words(1, 0, len(maps), 1)
    cost = 1 << len(end)
    for ri, ro, ext in maps:
        a, b, count = 1 << len(ri), 1 << len(ro), 1 << len(ext)
        assert max(a, b) <= 256 and a * b <= 16384 and len(ext) <= 24
        header += words(a, b, count) + offsets(ri).tobytes() + offsets(ro).tobytes()
        for i in range(0, 24, 8):
            row = offsets(ext[i : i + 8])
            header += np.pad(row, (0, 256 - len(row))).tobytes()
        cost += a * b * count
    return bytes(header), order, cost, width


def canonical(x, axis, row):
    """Factor a two-level bond into the rotated tensor Q and a unitary U."""
    v = np.moveaxis(x, axis, -1)
    mat = v.reshape(-1, 2)
    a, b = row @ mat
    length = np.hypot(abs(a), abs(b))
    u = (
        np.array([[a, b], [-b.conjugate(), a.conjugate()]]) / length
        if length
        else np.eye(2)
    )
    q = np.moveaxis((mat @ u.conj().T).reshape(v.shape), -1, axis)
    return q.astype("<c8"), u.astype("<c8")


class Link:
    def __init__(self, n, ts, observe=None, *, metal=True):
        self.n = n
        (
            self.seq,
            self.ax,
            self.parents,
            self.dep,
            self.stored,
            self.edges,
            self.eff,
            self.twin,
            self.reserve,
        ) = schedule(n, ts)
        self.head, self.order, self.cost, self.width = lower(self.seq, self.ax)
        self.ts = ts
        self.proj = {}
        self.into = {}
        for x, h in self.edges.items():
            count = 1 << (len(self.ax[x]) - 1)
            rng = np.random.default_rng(x)
            self.proj[x] = rng.normal(size=count) + 1j * rng.normal(size=count)
            self.into[x] = [
                (j, self.ax[x].index(k))
                for j, k in self.edges.items()
                if j != x and k != self.edges[self.twin[0]] and k in self.ax[x]
            ]
        self.cache = {}
        self.used = self.calls = self.total = 0
        self.observe = observe
        self.proc = None
        if not metal:
            return
        self.proc = subprocess.Popen(
            [executable("wire")], stdin=subprocess.PIPE, stdout=subprocess.PIPE
        )
        self.proc.stdin.write(words(1) + self.head)
        self.proc.stdin.flush()
        self.gpu, self.device = map(int, self.proc.stdout.readline().split())
        self.staging = (
            len(self.head)
            + 4
            + sum(t.nbytes for t in self.proj.values())
            + sum(16 << len(self.ax[x]) for x in self.seq)
        )
        self.buffers = self.staging + self.reserve + max(self.gpu, self.device)
        assert self.buffers < 128 << 20

    def save(self, key, t):
        assert key not in self.cache
        self.cache[key] = t
        self.used += sum(a.nbytes for a in t) if isinstance(t, tuple) else t.nbytes
        assert self.used <= self.reserve
        return t

    def original(self, x):
        if x == self.twin[0]:
            return [self.edges[x] if h == -1 else h for h in self.ax[x]]
        return self.ax[x]

    def base(self, x, w):
        if x < len(self.ts):
            a, v, q = self.ts[x]
            return (v if q < 0 else v[(w >> q) & 1]).transpose(
                [a.index(h) for h in self.ax[x]]
            )
        key = "join", x, w & self.dep[x]
        if key in self.cache:
            return self.cache[key]
        if self.observe:
            self.observe(*key)
        self.total += 1
        a, b = self.parents[x]
        t = join(
            self.base(a, w), self.ax[a], self.base(b, w), self.ax[b], self.original(x)
        )
        return self.save(key, t) if x in self.stored else t

    def prepare(self, w):
        parts = {}
        for x, h in self.edges.items():
            key = "split", x, w & self.eff[x]
            if key in self.cache:
                parts[x] = self.cache[key]
                continue
            if self.observe:
                self.observe(*key)
            self.total += 1
            v = self.base(x, w)
            # Apply all incoming two-level factors together, without a
            # temporary node keyed by only a subset of incoming bits.
            if self.into[x]:
                labels = list(range(v.ndim))
                out = labels.copy()
                args = [v, labels]
                for i, (j, axis) in enumerate(self.into[x]):
                    out[axis] = v.ndim + i
                    args.extend([parts[j][1], [out[axis], axis]])
                v = np.einsum(*args, out, optimize=False)
            parts[x] = self.save(
                key, canonical(v, self.original(x).index(h), self.proj[x])
            )
        z = parts[self.twin[0]][1] @ parts[self.twin[1]][1].T
        if self.observe:
            self.observe("center", BRIDGE, w, z)
        chain = []
        for x in self.seq:
            v = z if x == BRIDGE else parts[x][0] if x in parts else self.base(x, w)
            if x in self.order:
                v = v.transpose([self.ax[x].index(h) for h in self.order[x]])
            chain.append((v, self.order.get(x, self.ax[x])))
        return chain

    def __call__(self, w):
        self.calls += 1
        chain = self.prepare(w)
        if self.proc is None:
            return abs(contract(chain)) ** 2 * (1 << self.n)
        self.proc.stdin.write(
            words(0) + b"".join(v.tobytes(order="F") for v, _ in chain)
        )
        self.proc.stdin.flush()
        a, b, *_ = self.proc.stdout.readline().split()
        return abs(complex(float(a), float(b))) ** 2 * (1 << self.n)

    def __enter__(self):
        return self

    def __exit__(self, *args):
        if self.proc is None:
            return
        self.proc.stdin.close()
        if self.proc.wait() != 0 and args[0] is None:
            raise RuntimeError("Metal backend failed")
