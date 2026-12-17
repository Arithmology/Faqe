"""Contract translation-equivalent triples once and sum capped multiplicities."""

import random
from bisect import bisect_right
from math import comb

from .histories import mul, norm


def detect(prepared, n, limit):
    data, nv, outputs, fixed, _ = prepared
    hidden = set(range(nv)) - set(outputs)
    m = len(hidden)
    if n != 2 * m or len(outputs) != n or not m:
        return None
    local = {h: [] for h in hidden}
    for axes, t in data:
        if len(set(t)) == 1:
            continue
        hs = hidden.intersection(axes)
        if not hs:
            if len(set(map(norm, t))) != 1:
                return None
            continue
        if len(hs) != 1:
            return None
        h = next(iter(hs))
        local[h].append((axes, t))
    pattern = None
    links = {}
    seen = set()
    for h, group in local.items():
        if len(group) not in (3, 4) or group[0][0] != (h,):
            return None
        sig = tuple(t for _, t in group)
        if pattern is not None and sig != pattern:
            return None
        pattern = sig
        controls = []
        for axes, t in group[1:-1]:
            if len(axes) != 2 or axes[0] != h:
                return None
            controls.append(outputs[axes[1]])
        axes, t = group[-1]
        if len(axes) != 2 or axes[1] != h:
            return None
        leaf = outputs[axes[0]]
        y = controls[0]
        if y in links or leaf == y or leaf in seen or y in seen:
            return None
        seen.update((y, leaf))
        links[y] = (leaf, controls[-1])
    # Exact phase and conjugation identities imply simultaneous complement symmetry.
    (a, b), c = pattern[0]
    if c not in ((-b, a), (b, -a)):
        return None
    for t in pattern[1:-1]:
        (a, b) = t[0]
        if t != ((a, b), (a, -b), (a, -b), (a, b)):
            return None
    (a, b), (u, v), s, t = pattern[-1]
    if b or v or s != (-u, 0) or t != (a, 0):
        return None
    cycle = len(pattern) == 4
    if cycle:
        order = []
        y = min(links)
        while y in links:
            leaf, z = links.pop(y)
            order.append((leaf, y))
            y = z
        if links or y != order[0][1]:
            return None
    else:
        order = [(x, y) for y, (x, _) in links.items()]
    # At most m+1 cumulative records, each with a weight and its prefix.
    # Three temporary arrays of at most m+2 scalar values.
    bound = 5 * m + 8
    if bound > limit:
        return None
    return Ring(pattern, order, fixed, cycle, bound)


def masses(pattern, flip):
    # y=0 and the next control equals flip. Complement swaps the two leaves.
    u, v = pattern[0]
    for j, t in enumerate(pattern[1:-1]):
        k = 2 * flip if j == 1 else 0
        u, v = mul(u, t[k]), mul(v, t[k + 1])
    w = pattern[-1]

    def weight(x):
        a, b = mul(u, w[x])
        c, d = mul(v, w[x + 2])
        return norm((a + c, b + d))

    return weight(0), weight(1)


def powers(size, low, high):
    if not low:
        for i in range(size):
            yield 0
        yield high**size
        return
    a = low**size
    for i in range(size + 1):
        yield a
        if i < size:
            a = (a // low) * high


def choose(size, k, rng):
    for i in range(size):
        if not k:
            break
        if k == size - i or rng.randrange(size - i) < k:
            yield i
            k -= 1
    assert not k


class Ring:
    def __init__(self, pattern, order, fixed, cycle, bound):
        self.order = order
        self.fixed = fixed
        self.m = m = len(order)
        self.cycle = cycle
        self.parts = [masses(pattern, i) for i in range(1 + cycle)]
        self.hi = [int(a < b) for a, b in self.parts]
        A, B = sorted(self.parts[0])
        C, D = sorted(self.parts[-1])
        assert A + B == C + D > 0
        self.norm = (2 * (A + B)) ** m
        self.cap = 8 * self.norm
        self.bound = bound

    def row(self, t):
        m = self.m
        A, B = sorted(self.parts[0])
        C, D = sorted(self.parts[-1])
        cap = self.cap
        raw = list(powers(t, C, D))
        sums = [0]
        counts = [0]
        ways = 1
        for b, value in enumerate(raw):
            sums.append(sums[-1] + ways * value)
            counts.append(counts[-1] + ways)
            if b < t:
                ways = ways * (t - b) // (b + 1)
        assert counts[-1] == 1 << t
        groups = []
        ends = []
        clipped = total = 0
        copies = 2 * comb(m, t) if self.cycle else 1 << m
        for a, x in enumerate(powers(m - t, A, B)):
            base = x << (2 * m)
            if base:
                cut = bisect_right(raw, cap // base)
                low = base * sums[cut]
                high = counts[-1] - counts[cut]
                clipped += high * copies
                mass = copies * (low + cap * high)
                if mass:
                    total += mass
                    groups.append((t, a, cut, base, copies, low))
                    ends.append(total)
            if a < m - t:
                copies = copies * (m - t - a) // (a + 1)
        cells = len(groups) + len(ends) + len(sums) + len(counts) + len(raw)
        assert cells <= self.bound and total > 0
        return groups, ends, sums, counts, clipped, cells

    def locate(self, row, rank):
        groups, ends, sums, counts, *_ = row
        i = bisect_right(ends, rank)
        start = ends[i - 1] if i else 0
        t, a, cut, base, copies, low = groups[i]
        p = (rank - start) // copies
        if p < low:
            b = bisect_right(sums, p // base, 0, cut + 1) - 1
        else:
            b = bisect_right(counts, counts[cut] + (p - low) // self.cap, cut) - 1
        return t, a, b

    def word(self, t, a, b, rng):
        flips = set(choose(self.m, t, rng))
        pos = [set(choose(self.m - t, a, rng)), set(choose(t, b, rng))]
        at = [0, 0]
        bit = rng.getrandbits(1) if self.cycle else 0
        word = self.fixed
        for i, (leaf, y) in enumerate(self.order):
            change = int(i in flips)
            if not self.cycle:
                bit = rng.getrandbits(1)
            x = self.hi[change] ^ bit ^ int(at[change] not in pos[change])
            at[change] += 1
            word ^= (bit << y) | (x << leaf)
            bit ^= change
        return word

    def draw(self, seed, k, *, rng=None, watch=None, budget=None):
        if type(k) is not int or k < 1:
            raise ValueError("Invalid draw count")
        rng = random.Random(seed) if rng is None else rng
        # Exact weighted union of disjoint classes. No output bits are
        # generated until every row has contributed to normalization.
        mass = groups = peak = clipped = updates = 0
        slots = [None] * k
        for t in sorted(
            range(0, self.m + 1 if self.cycle else 1, 2),
            key=lambda j: abs(self.m - 2 * j),
        ):
            row = self.row(t)
            amount = row[1][-1]
            mass += amount
            peak = max(peak, row[-1])
            clipped += row[-2]
            groups += len(row[0])
            if watch:
                watch("row", t, 0)
            for i in range(k):
                rank = rng.randrange(mass)
                if rank < amount:
                    slots[i] = self.locate(row, rank)
                    updates += 1
            del row
        assert 0 < mass <= self.norm << (2 * self.m)
        out = [self.word(*slot, rng) for slot in slots]
        return out, dict(
            method="cycle" if self.cycle else "pairs",
            cells=peak,
            groups=groups,
            calls=0,
            paths=0,
            updates=updates,
            clipped=str(clipped),
        )
