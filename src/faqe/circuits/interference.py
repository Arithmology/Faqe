"""Sum quadratic hidden phases in the doubled amplitude before sampling."""

import random

from .histories import Plan, factors, mul, norm
from .rings import detect


def ones(x):
    while x:
        b = x & -x
        yield b.bit_length() - 1
        x ^= b


def nullspace(columns):
    pivots = {}
    for i, c in enumerate(columns):
        index = 1 << i
        while c:
            j = c.bit_length() - 1
            if j not in pivots:
                pivots[j] = c, index
                break
            v, t = pivots[j]
            c ^= v
            index ^= t
        if not c:
            yield index


def affine(equations, active):
    pivots = {}
    for mask, v in equations:
        while mask:
            j = mask.bit_length() - 1
            if j not in pivots:
                pivots[j] = mask, v
                break
            u, t = pivots[j]
            mask ^= u
            v ^= t
        assert mask or not v

    def solve(x, rhs):
        for j in sorted(pivots):
            mask, v = pivots[j]
            x |= (((x & mask).bit_count() ^ (v & rhs)) & 1) << j
        return x

    return solve(0, 1), [solve(1 << j, 0) for j in sorted(active) if j not in pivots]


def phase(table):
    a, b = table[0]
    turns = {(a, b): 0, (-b, a): 1, (-a, -b): 2, (b, -a): 3}
    if not (a or b) or any(t not in turns for t in table):
        return None
    vals = [turns[t] for t in table]
    if len(vals) == 4 and (vals[3] - vals[2] - vals[1]) % 2:
        return None
    return vals


def reduce_phases(prepared, n):
    data, nv, outputs, fixed, z = prepared
    hidden = {x: i for i, x in enumerate(sorted(set(range(nv)) - set(outputs)))}
    classifications = []
    exceptional = set()
    # Only the hidden-dependent factors have to be Clifford phases.
    # Classification is exact in Gaussian integers. No nearest-angle test.
    for axes, table in data:
        if any(x in hidden for x in axes):
            p = phase(table)
            if p is None:
                exceptional.update(x for x in axes if x in hidden)
                if len(exceptional) > 1:
                    return None
            classifications.append((axes, p))
    special = next(iter(exceptional), None)
    hidden = {x: i for i, x in enumerate(sorted(set(hidden) - exceptional))}
    h = len(hidden)
    external = dict(outputs)
    if exceptional:
        external[special] = n
    phases = []
    adjustments = 0
    boundary = []
    for axes, p in classifications:
        if not any(x in hidden for x in axes):
            continue
        phases.append((axes, p))
        if special in axes:
            adjustments += p[1 << axes.index(special)]
    lin = [0] * h
    rows = [0] * h
    cross = [0] * h
    scale = 1
    weights = []
    for axes, t in data:
        if any(x in hidden for x in axes):
            scale *= norm(t[0])
        elif special in axes:
            boundary.append((tuple(external[x] for x in axes), t))
        else:
            vals = tuple(map(norm, t))
            if len(set(vals)) == 1:
                scale *= vals[0]
            else:
                weights.append((tuple(outputs[x] for x in axes), vals))
    for axes, p in phases:
        for i, x in enumerate(axes):
            if x in hidden:
                lin[hidden[x]] += p[1 << i]
        if len(axes) == 2 and (p[3] - p[2] - p[1]) % 4:
            a, b = axes
            if b not in hidden:
                a, b = b, a
            j = hidden[b]
            if a in hidden:
                i = hidden[a]
                rows[i] ^= 1 << j
                rows[j] ^= 1 << i
            else:
                cross[j] ^= 1 << external[a]
    matrix = [
        row | ((coeff & 1) << i)
        for i, (coeff, row) in enumerate(zip(lin, rows, strict=True))
    ]
    equations = []
    sign_mask = 0
    # Appending the exceptional bit's coupling column gives either a
    # translation between the two Gauss sums or two disjoint supports.
    if exceptional:
        matrix.append(sum(((m >> n) & 1) << i for i, m in enumerate(cross)))
    translate = False
    for d in nullspace(matrix):
        is_translation = d >> h
        d &= (1 << h) - 1
        # q(d) counts each off-diagonal term once. The phase restricted
        # to the binary kernel is a sign character.
        q = label = 0
        for i in ones(d):
            q += lin[i] + 2 * (rows[i] & d & ((1 << i) - 1)).bit_count()
            label ^= cross[i]
        if is_translation:
            sign_mask = label & ((1 << n) - 1)
            adjustments -= q
            translate = True
            continue
        assert q % 2 == 0
        equations.append((label, (q // 2) & 1))
    # If the two supports are disjoint, the exceptional bit is a
    # deterministic affine function of the measurement.
    selector = None
    if exceptional and not translate:
        m, v = next(eq for eq in equations if eq[0] >> n)
        selector = (m ^ (1 << n), v)
        projected = [(x ^ m, y ^ v) if x >> n else (x, y) for x, y in equations]
    else:
        projected = equations
    offset, basis = affine(projected, outputs.values())
    plan = PhasePlan()
    plan.n = n
    plan.h = h
    plan.nullity = len(equations)
    plan.scale = scale << (h + len(equations))
    plan.norm = z
    plan.outputs = basis
    plan.offset = offset
    plan.fixed = fixed
    plan.weights = weights
    plan.boundary = boundary
    plan.sign_mask = sign_mask
    plan.selector = selector
    plan.turn = ((1, 0), (0, 1), (-1, 0), (0, -1))[adjustments % 4]
    if not weights and not boundary:
        assert plan.scale << len(basis) == z
    return plan


class PhasePlan:
    def word(self, index):
        x = self.offset
        for i in ones(index):
            x ^= self.outputs[i]
        return x ^ self.fixed

    def weight(self, w):
        value = self.scale
        x = w ^ self.fixed
        for axes, table in self.weights:
            key = sum(((x >> q) & 1) << i for i, q in enumerate(axes))
            value *= table[key]
        if self.boundary:

            def part(bit):
                u = x | (bit << self.n)
                a = (1, 0)
                for axes, t in self.boundary:
                    j = sum(((u >> q) & 1) << i for i, q in enumerate(axes))
                    a = mul(a, t[j])
                return a

            if self.selector is not None:
                m, v = self.selector
                amp = part(((x & m).bit_count() ^ v) & 1)
            else:
                a, b = part(0)
                c, d = mul(self.turn, part(1))
                sign = -1 if (x & self.sign_mask).bit_count() & 1 else 1
                amp = a + sign * c, b + sign * d
            value *= norm(amp)
        return value

    def draw(self, seed, k, *, watch=None, rng=None, budget=None):
        if type(k) is not int or k < 1:
            raise ValueError("Invalid draw count")
        rng = random.Random(seed) if rng is None else rng
        if not (self.weights or self.boundary) or not self.outputs:
            out = [self.word(rng.getrandbits(len(self.outputs))) for _ in range(k)]
            stats = dict(calls=0, paths=0, cells=0)
        else:
            out, stats = Plan.draw(self, seed, k, watch=watch, rng=rng, budget=budget)
        return out, dict(
            method="phase",
            defect=int(bool(self.boundary)),
            hidden=self.h,
            nullity=self.nullity,
            free=len(self.outputs),
            **stats,
        )

    def cursor(self, watch):
        return MassCursor(self, watch)


class MassCursor:
    def __init__(self, plan, watch):
        self.p = plan
        self.watch = watch
        self.calls = 0

    def seek(self, i):
        self.word = self.p.word(i)

    def mass(self):
        if self.watch:
            self.watch("score", self.word, 0)
        self.calls += 1
        return self.p.weight(self.word)

    def stats(self):
        return dict(calls=self.calls, paths=0, cells=0)


def compile_exact(circuit, cells=65536):
    if type(cells) is not int or cells < 0:
        raise ValueError("Invalid entry limit")
    data = factors(circuit)
    ring = detect(data, circuit.n, cells)
    if ring is not None:
        return ring
    phase_plan = reduce_phases(data, circuit.n)
    if phase_plan is not None:
        return phase_plan
    return Plan(circuit, cells=cells, _prepared=data)
