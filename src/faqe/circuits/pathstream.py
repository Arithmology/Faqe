"""One chain of linear maps. Each side branch is populated lazily."""

import json
import struct
import subprocess
from pathlib import Path

import numpy as np

from ..native import executable
from .plan import layout


def offsets(bits):
    a = [0]
    for k in bits:
        a.extend([x + (1 << k) for x in a])
    return np.array(a, dtype="<u4")


def words(*v):
    return struct.pack("<%dI" % len(v), *v)


def outline(ts):
    tree = json.loads(Path(__file__).with_name("online32.json").read_text())
    steps, ax, *_ = layout([t[0] for t in ts], tree, [])
    par = {z: (a, b) for a, b, z, h in steps}

    def merge(a, b):
        z = len(ax)
        ax.append(tuple(k for k in ax[a] + ax[b] if not (k in ax[a] and k in ax[b])))
        par[z] = (a, b)
        return z

    # Merge four extra output bits into the first map before crossing the wide region.
    first = merge(merge(568, 585), 516)
    last = merge(411, merge(merge(408, 398), 399))
    mid = []
    z = 779
    while z != 570:
        a, b = par[z]
        if z != 586:
            mid.append(b)
        z = a
    nodes = [551, first] + mid[::-1] + [last, 809]
    dep = {i: (1 << q if q >= 0 else 0) for i, (_, _, q) in enumerate(ts)}
    lineage = {}

    def visit(i):
        if i not in par:
            lineage[i] = 1 << i
            return
        a, b = par[i]
        visit(a)
        visit(b)
        dep[i] = dep[a] | dep[b]
        assert not lineage[a] & lineage[b]
        lineage[i] = lineage[a] | lineage[b]

    for i in nodes:
        visit(i)
    assert sum(lineage[i] for i in nodes) == (1 << len(ts)) - 1
    return nodes, par, ax, dep, lineage


def compile_maps(ts):
    nodes, par, ax, dep, lin = outline(ts)
    nodes.remove(593)
    nodes.insert(1, 593)
    nodes.remove(434)
    nodes.insert(-1, 434)
    original = ax
    # Keep both projection labels outside the state. Their endpoints are last.
    ax = [tuple(b for b in a if b not in (413, 458)) for a in original]
    frontier = set(ax[nodes[0]])
    layout = {k: i for i, k in enumerate(sorted(frontier))}
    used = set(layout.values())
    start = [layout[k] for k in ax[nodes[0]]]
    cost = np.zeros(23)
    maps = []
    for z in nodes[1:-1]:
        inp = [k for k in ax[z] if k in frontier]
        out = [k for k in ax[z] if k not in frontier]
        reads = [layout[k] for k in inp]
        free = sorted(set(range(23)) - used)
        used.difference_update(reads)
        frontier.difference_update(inp)
        outside = sorted(used)
        pos = (reads + free)[: len(out)]
        assert len(pos) == len(out)
        for k, r in zip(out, pos):
            layout[k] = r
        used.update(pos)
        frontier.update(out)
        for r in set(pos + reads):
            cost[r] += 1 << (len(outside) + max(len(inp), len(out)))
        maps.append((z, inp, out, reads, pos, outside))
    assert frontier == set(ax[nodes[-1]])
    end = [layout[k] for k in ax[nodes[-1]]]
    rank = np.argsort(np.argsort(cost)).tolist()

    def conv(seq):
        return [rank[i] for i in seq]

    def index(rows):
        return offsets(conv(rows)).tobytes()

    header = bytearray(
        words(len(maps), len(start), len(end)) + index(start) + index(end)
    )
    order = {}
    cmac = 0
    levels = 3
    groups = []
    # Within each panel, the same inactive physical bits partition every map.
    lo = 0
    while lo < len(maps):
        k = levels if len(maps[lo][-1]) >= 18 and lo > 3 else 0
        hi = lo + 1
        keep = {r for r in maps[lo][-1] if rank[r] >= 14}
        if k:
            while (
                hi < len(maps)
                and len(keep.intersection(maps[hi][-1])) >= k
                and len(maps[hi][-1]) >= 17
            ):
                keep.intersection_update(maps[hi][-1])
                hi += 1
        if hi - lo < 2:
            k = 0
        groups.append((lo, hi, sorted(conv(keep), reverse=True)[:k]))
        lo = hi
    header += words(len(groups))
    for lo, hi, bits in groups:
        header += words(lo, hi, 1 << len(bits))
    for idx, (z, inp, out, ri, ro, ext) in enumerate(maps):
        order[z] = inp + out
        ni, no, count = 1 << len(inp), 1 << len(out), 1 << len(ext)
        assert max(ni, no) <= 256 and len(ext) <= 24 and ni * no <= 16384
        header += words(ni, no, count) + index(ri) + index(ro)
        bits = next(bits for lo, hi, bits in groups if lo <= idx < hi)
        ex = sorted(set(conv(ext)) - set(bits)) + bits
        for i in range(0, 24, 8):
            row = offsets(ex[i : i + 8])
            header += np.pad(row, (0, 256 - len(row))).tobytes()
        cmac += ni * no * count
    cmac += 1 << len(end)
    order[593] += [458, 413]
    order[434] += [413]
    order[809] = list(ax[809]) + [458]
    return nodes, par, original, dep, order, bytes(header), 4 * cmac


# Move one compact two-by-two factor from each named node along a real
# network bond. All directions point toward the two halves of node 593.
PORTS = {551: 364, 509: 405, 816: 480, 809: 458, 763: 429, 819: 488, 426: 415, 434: 413}
LEFT = 0x33333333
RIGHT = 0xCCCCCCCC


def rotate(t, axis, probe):
    """Givens QR of one fixed projection. The returned factors multiply to t."""
    x = np.moveaxis(t, axis, -1)
    rows = x.reshape(-1, 2)
    a, b = probe @ rows
    norm = np.hypot(abs(a), abs(b))
    if not norm:
        raise ArithmeticError("Zero pivot")
    u = np.array([[a, b], [-b.conjugate(), a.conjugate()]], dtype=np.complex128) / norm
    q = rows @ u.conj().T
    return np.moveaxis(q.reshape(x.shape), -1, axis).astype("<c8"), u.astype("<c8")


def absorb(t, axis, u):
    return np.moveaxis(np.tensordot(u, t, axes=(1, axis)), 0, axis)


def join(a, ax, b, bx, out):
    common = [x for x in ax if x in bx]
    v = np.tensordot(
        a, b, axes=([ax.index(x) for x in common], [bx.index(x) for x in common])
    )
    free = [x for x in tuple(ax) + tuple(bx) if x not in common]
    return np.asfortranarray(v.transpose([free.index(x) for x in out]), dtype="<c8")


def half(w):
    w &= LEFT
    w = (w | (w >> 2)) & 0x0F0F0F0F
    w = (w | (w >> 4)) & 0x00FF00FF
    return (w | (w >> 8)) & 65535


class Factors:
    def __init__(self, ts):
        self.ts = ts
        self.nodes, self.par, self.ax, self.dep, self.order, self.header, self.cmac = (
            compile_maps(self.ts)
        )
        self.memo = {}
        self.builds = self.cached = 0
        self.probes = {}
        for i in PORTS:
            n = 1 << (len(self.ax[i]) - 1)
            rng = np.random.default_rng(i)
            self.probes[i] = rng.normal(size=n) + 1j * rng.normal(size=n)
        self.outaxes = {i: self.order.get(i, self.ax[i]) for i in self.nodes}
        self.halves = np.empty((2, 65536, 2, 2, 2, 2), dtype="<c8")
        self.ready = np.zeros((2, 65536), dtype="u1")
        self.rightax = (413, 442, 496, 458)
        self.maxmemo = (
            self.halves.nbytes
            + self.ready.nbytes
            + sum(v.nbytes for v in self.probes.values())
        )
        self.maxmemo += sum(
            8 << (len(self.ax[i]) + self.dep[i].bit_count())
            for i in self.par
            if i in self.dep and i not in (589, 593)
        )
        self.maxmemo += sum(
            (32 if i in PORTS else 0) << self.dep[i].bit_count()
            for i in (551, 816, 809, 763, 819)
        )
        self.maxmemo += sum(
            ((8 << len(self.ax[i])) + 32) << bits
            for i, bits in [(509, 7), (426, 4), (434, 6)]
        )
        self.maxmemo += sum(
            8 << (len(self.ax[i]) + bits)
            for i, bits in [(434, 2), (587, 7), (588, 6), (592, 10)]
        )

    def store(self, key, v):
        self.memo[key] = v
        self.cached += sum(t.nbytes for t in (v if isinstance(v, tuple) else (v,)))
        self.builds += 1
        return v

    def split(self, i, t):
        q, u = rotate(t, self.ax[i].index(PORTS[i]), self.probes[i])
        order = self.outaxes[i]
        q = np.asfortranarray(q.transpose([self.ax[i].index(x) for x in order]))
        return q, u

    def base(self, i, w):
        if i < len(self.ts):
            _, v, q = self.ts[i]
            return v if q < 0 else v[(w >> q) & 1]
        key = (i, w & self.dep[i])
        if key in self.memo:
            return self.memo[key]
        a, b = self.par[i]
        # Cache the split in place of its original large input.
        special = i in PORTS
        order = self.ax[i] if special else self.outaxes.get(i, self.ax[i])
        v = join(self.base(a, w), self.ax[a], self.base(b, w), self.ax[b], order)
        if i in (551, 816, 809, 763, 819):
            v = self.split(i, v)
        return self.store(key, v)

    def transfer(self, i, w, mask, child, start=None, tag=None):
        key = (tag or -i, w & mask)
        if key in self.memo:
            return self.memo[key]
        v = self.base(i, w) if start is None else start
        t = absorb(v, self.ax[i].index(PORTS[child]), self.parts[child][1])
        if tag is None:
            t = self.split(i, t)
        return self.store(key, t)

    def root(self, w):
        a, b = half(w), half(w >> 2)
        x = self.halves[0, a]
        y = self.halves[1, b]
        if not self.ready[0, a]:
            t = self.transfer(587, w, self.dep[551], 509, tag="l")
            x[:] = absorb(t, self.ax[587].index(480), self.parts[816][1])
            self.ready[0, a] = 1
            self.builds += 1
            self.cached += x.nbytes
        if not self.ready[1, b]:
            t = self.transfer(588, w, 0x88CC, 434, tag="r")
            z = self.transfer(592, w, 0xCCCC4400, 809, tag="s")
            y[:] = join(t, self.ax[588], z, self.ax[592], self.rightax)
            self.ready[1, b] = 1
            self.builds += 1
            self.cached += y.nbytes
        return join(x, self.ax[587], y, self.rightax, self.outaxes[593])

    def prepare(self, w):
        self.parts = {i: self.base(i, w) for i in (551, 816, 809, 763, 819)}
        self.parts[509] = self.transfer(509, w, self.dep[551], 551)
        self.parts[426] = self.transfer(426, w, 0x8844, 819)
        t = self.transfer(434, w, 0x88, 763, tag="q")
        self.parts[434] = self.transfer(434, w, 0x88CC, 426, t)
        return self.root(w)


class Evaluator(Factors):
    def __init__(self, ts, *, metal=True):
        super().__init__(ts)
        self.proc = None
        if not metal:
            return
        header = words(1) + self.header
        self.staging = len(header) + 2 * sum(8 << len(self.ax[i]) for i in self.nodes)
        self.proc = subprocess.Popen(
            [executable("stream")], stdin=subprocess.PIPE, stdout=subprocess.PIPE
        )
        self.proc.stdin.write(header)
        self.proc.stdin.flush()
        self.buffers, self.device = map(int, self.proc.stdout.readline().split())
        self.reserved = self.buffers + self.maxmemo + self.staging
        assert max(self.buffers, self.device) + self.maxmemo + self.staging <= 336 << 20

    def __call__(self, w):
        if type(w) is not int or not 0 <= w < 1 << 32:
            raise ValueError("32-bit word required")
        root = self.prepare(w)
        chain = []
        for i in self.nodes:
            v = (
                root
                if i == 593
                else self.parts[i][0]
                if i in self.parts
                else self.base(i, w)
            )
            chain.append((v, self.outaxes[i]))
        if self.proc is None:
            return abs(contract(chain, (458, 413))) ** 2 * (1 << 32)
        self.proc.stdin.write(
            words(0) + b"".join(v.tobytes(order="F") for v, _ in chain)
        )
        self.proc.stdin.flush()
        re, im, t, g, peak = self.proc.stdout.readline().split()
        assert self.cached <= self.maxmemo
        p = abs(complex(float(re), float(im))) ** 2 * (1 << 32)
        return p

    def __enter__(self):
        return self

    def __exit__(self, *args):
        if self.proc is None:
            return
        self.proc.stdin.close()
        if self.proc.wait() != 0 and args[0] is None:
            raise RuntimeError("Metal backend failed")


def contract(chain, cuts=()):
    """NumPy backend. Sum over the same external projection bits as Metal."""
    amplitude = 0j
    for word in range(1 << len(cuts)):
        current = np.array(1.0, dtype=np.complex64)
        active = []
        for tensor, axes in chain:
            if cuts:
                tensor = tensor[
                    tuple(
                        (word >> cuts.index(a)) & 1 if a in cuts else slice(None)
                        for a in axes
                    )
                ]
                axes = [a for a in axes if a not in cuts]
            shared = [a for a in axes if a in active]
            keep = [a for a in active if a not in shared] + [
                a for a in axes if a not in shared
            ]
            if len(keep) > 23:
                raise ArithmeticError("Unexpected contraction width")
            current = np.tensordot(
                current,
                tensor,
                axes=(
                    [active.index(a) for a in shared],
                    [axes.index(a) for a in shared],
                ),
            )
            active = keep
        if active:
            raise ArithmeticError("Uncontracted output")
        amplitude += current.item()
    return amplitude
