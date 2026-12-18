"""Exact bounded-workspace contraction of a finite local gate program.

Integers represent complex pairs in common per-gate units. Only requested
separator entries are evaluated. Excess variables remain as loop counters.
"""

import math
import random
from collections import defaultdict

from .local_program import Parity, Wire
from .ordered import weights

ONE = (1, 0)
ZERO = (0, 0)


def mul(x, y):
    a, b = x
    c, d = y
    return (a * c - b * d, a * d + b * c)


def div(x, y):
    a, b = x
    c, d = y
    den = c * c + d * d
    r, rr = divmod(a * c + b * d, den)
    i, ri = divmod(b * c - a * d, den)
    assert not rr and not ri
    return r, i


def norm(z):
    a, b = z
    return a * a + b * b


def coefficients(*zs):
    flat = [q.as_integer_ratio() for z in zs for q in (z.real, z.imag)]
    den = math.lcm(*(d for _, d in flat))
    values = [a * (den // d) for a, d in flat]
    g = math.gcd(*values)
    if not g:
        raise ValueError("Zero gate")
    return [(x // g, y // g) for x, y in zip(values[::2], values[1::2])]


def factors(circuit):
    n = circuit.n
    if n < 1 or sorted(circuit.measure) != list(range(n)):
        raise ValueError("Expected a complete measurement")
    state = [(-1, 0)] * n
    data = []
    z = 1
    nv = 0

    def add(ports, table):
        # The value on a deterministic wire is a constant or a flipped bit.
        ids = tuple(v for v, f in ports if v >= 0)
        values = []
        for i in range(1 << len(ids)):
            k = 0
            for v, flip in ports:
                b = flip if v < 0 else flip ^ ((i >> ids.index(v)) & 1)
                k = 2 * k + b
            values.append(table[k])
        data.append((ids, tuple(values)))

    for op in circuit.ops:
        i = op.q
        if not 0 <= i < n:
            raise ValueError("Invalid wire")
        if isinstance(op, Wire):
            a, b = coefficients(op.a, op.b)
            z *= norm(a) + norm(b)
            v, t = state[i]
            if a == ZERO or b == ZERO:
                flip = int(a == ZERO)
                u = b if flip else a
                add((state[i],), (u, (-u[0], u[1]) if flip else (u[0], -u[1])))
                state[i] = (v, t ^ flip)
            else:
                nxt = (nv, 0)
                nv += 1
                add((nxt, state[i]), (a, (-b[0], b[1]), b, (a[0], -a[1])))
                state[i] = nxt
        elif isinstance(op, Parity):
            j = op.other
            if i == j or not 0 <= j < n:
                raise ValueError("Bad parity gate")
            (d,) = coefficients(op.d)
            c = d[0], -d[1]
            z *= norm(d)
            add((state[i], state[j]), (d, c, c, d))
        else:
            raise ValueError("Unknown gate")
    fixed = sum(flip << circuit.measure[i] for i, (v, flip) in enumerate(state))
    outputs = {v: circuit.measure[i] for i, (v, _) in enumerate(state) if v >= 0}
    assert len(outputs) == sum(v >= 0 for v, _ in state)
    return data, nv, outputs, fixed, z


class Plan:
    def __init__(self, circuit, width=16, cells=65536, *, _prepared=None):
        if width < 0 or cells < 0:
            raise ValueError("Negative plan bound")
        data, nv, outputs, self.fixed, self.norm = (
            factors(circuit) if _prepared is None else _prepared
        )
        self.n = circuit.n
        self.limit = cells
        self.inputs = len(data)
        self.payload = sum(len(t) for a, t in data)
        self.nodes = []
        incidence = defaultdict(set)
        active = set()

        def install(axes, table=None, parents=(), bit=None):
            index = len(self.nodes)
            self.nodes.append((axes, table, parents, bit))
            active.add(index)
            for x in axes:
                incidence[x].add(index)

        for axes, table in data:
            install(axes, table)
        hidden = set(range(nv)) - set(outputs)
        spent = 0

        # Plan using scopes alone. An entry's two summands both participate
        # in that entry. No probe, trial contraction or overflow restart.
        def scope(x):
            return set().union(*(self.nodes[j][0] for j in incidence[x])) - {x}

        while hidden:
            x = min(hidden, key=lambda a: (len(scope(a)), a))
            frontier = scope(x)
            w = len(frontier)
            if w > width or w >= cells.bit_length() or spent + (1 << w) > cells:
                break
            spent += 1 << w
            before = tuple(sorted(incidence[x]))
            for j in before:
                for v in self.nodes[j][0]:
                    incidence[v].remove(j)
                active.remove(j)
            install(tuple(sorted(frontier)), None, before, x)
            hidden.remove(x)
        self.roots = tuple(sorted(active))
        self.aux = tuple(sorted(hidden, key=lambda a: (len(incidence[a]), a)))
        self.outputs = tuple(sorted(outputs.items(), key=lambda kv: kv[1]))
        self.h = len(hidden)
        self.reserved = spent
        assert spent <= cells
        self.inc = {x: tuple(sorted(incidence[x])) for x in (*self.aux, *outputs)}

    def profile(self):
        return dict(
            inputs=self.inputs,
            entries=self.payload,
            internal=len(self.nodes) - self.inputs,
            reserved=self.reserved,
            remaining=self.h,
            measured=len(self.outputs),
            max_factor=max((len(x[0]) for x in self.nodes), default=0),
        )

    def cursor(self, watch=None):
        return Cursor(self, watch)

    def draw(self, seed, k, *, rng=None, watch=None, budget=None):
        """One bounded partial permutation, followed by its untouched suffix."""
        if type(k) is not int or k < 1:
            raise ValueError("Expected at least one shot")
        size = 1 << len(self.outputs)
        if budget is None:
            budget = min(size, 16 * (self.n + k))
        if not 0 <= budget <= size:
            raise ValueError("Invalid shuffle budget")
        cursor = self.cursor(watch)
        rng = random.Random(seed) if rng is None else rng
        # randrange accepts widths beyond Py_ssize_t. Exhaustive tests supply index.
        index = getattr(rng, "index", rng.randrange)
        slots = [None] * k
        final = bytearray(k)
        cap = 8 * self.norm
        total = done = i = peak = 0
        swaps = {}

        def result():
            assert peak <= budget and None not in slots
            return slots, dict(budget=budget, peak=peak, **cursor.stats())

        def hit(a, b):
            return a == b or (a > 0 and rng.randrange(b) < a)

        def take(pos):
            nonlocal i, peak
            front = swaps.pop(i, i)
            selected = front
            if pos != i:
                selected = swaps.get(pos, pos)
                swaps[pos] = front
            peak = max(peak, len(swaps))
            i += 1
            cursor.seek(selected ^ (selected >> 1))
            return min(cursor.mass() << self.n, cap)

        while i < budget:
            r = size - i
            if total and hit(total, total + cap * r):
                done += 1
                if done == k:
                    return result()
                continue
            a = take(i + index(r))
            if hit(a, cap):
                slots[done] = cursor.word
                done += 1
                if done == k:
                    return result()
            total += a
            if a:
                for j in range(done, k):
                    if hit(a, total):
                        slots[j] = cursor.word
        pending = k - done
        for j in range(done, k):
            if total and hit(total, total + cap * (size - i)):
                final[j] = 1
                pending -= 1
        if not pending:
            return result()
        while i < size:
            a = take(i)
            if not (a or total):
                continue
            fresh, old, scale = weights(total, a, size - i + 1, cap)
            for j in range(done, k):
                if final[j]:
                    continue
                roll = rng.randrange(scale)
                if roll < fresh + old:
                    if roll < fresh:
                        slots[j] = cursor.word
                    final[j] = 1
                    pending -= 1
                elif a and hit(a, total + a):
                    slots[j] = cursor.word
            total += a
            if pending == 0:
                return result()
        raise AssertionError("Invalid normalization")


class Cursor:
    def __init__(self, plan, watch):
        self.plan = plan
        self.watch = watch
        self.word = plan.fixed
        self.bits = 0
        self.cache = {}
        self.visits = self.calls = self.updates = self.products = self.divisions = 0
        self.live = {}
        self.product = ONE
        self.zeros = 0
        self.index = 0

    def seek(self, index):
        change = index ^ self.index
        self.index = index
        affected = set()
        while change:
            mask = change & -change
            change ^= mask
            v, q = self.plan.outputs[mask.bit_length() - 1]
            self.bits ^= 1 << v
            self.word ^= 1 << q
            if self.calls:
                affected.update(self.plan.inc[v])
        # Do not evaluate intermediate words while moving between two
        # requested targets which differ at several measured bits.
        for j in sorted(affected) if self.calls else self.plan.roots:
            self.replace(j)

    def evaluate(self, j, bits):
        axes, table, children, bit = self.plan.nodes[j]
        key = sum(((bits >> v) & 1) << i for i, v in enumerate(axes))
        if table is not None:
            return table[key]
        ident = (j, key)
        if ident not in self.cache:
            if self.watch:
                self.watch("cell", j, key)
            x = y = 0
            for b in (0, 1):
                local = (bits & ~(1 << bit)) | (b << bit)
                term = ONE
                for c in children:
                    t = yield c, local
                    if t == ZERO:
                        term = ZERO
                        break
                    if term == ONE:
                        term = t
                    elif t != ONE:
                        term = mul(term, t)
                        self.products += 1
                x += term[0]
                y += term[1]
            self.cache[ident] = (x, y)
        return self.cache[ident]

    def value(self, j, bits):
        stack = [self.evaluate(j, bits)]
        ret = None
        while stack:
            try:
                c, entry = stack[-1].send(ret)
            except StopIteration as stop:
                stack.pop()
                ret = stop.value
            else:
                stack.append(self.evaluate(c, entry))
                ret = None
        return ret

    def replace(self, j):
        new = self.value(j, self.bits)
        old = self.live.get(j, ONE)
        if old == new:
            return
        self.live[j] = new
        self.updates += 1
        if old == ZERO:
            self.zeros -= 1
        elif old != ONE:
            self.product = div(self.product, old)
            self.divisions += 1
        if new == ZERO:
            self.zeros += 1
        elif new != ONE:
            self.product = mul(self.product, new)
            self.products += 1

    def flip(self, v):
        self.bits ^= 1 << v
        for j in self.plan.inc[v]:
            self.replace(j)

    def amplitude(self):
        p = self.plan
        self.calls += 1
        if self.watch:
            self.watch("score", self.word, 0)
        x = y = 0
        # Each successive block starts exactly where the preceding one
        # ended on the hidden bits. seek batches any measured changes.
        for i in range(1 << p.h):
            if i:
                self.flip(p.aux[(i & -i).bit_length() - 1])
            if self.watch:
                self.watch("path", self.word, self.bits)
            self.visits += 1
            if not self.zeros:
                a, b = self.product
                x += a
                y += b
        return x, y

    def mass(self):
        return norm(self.amplitude())

    def stats(self):
        assert (
            self.visits == self.calls << self.plan.h
            and len(self.cache) <= self.plan.reserved
        )
        return dict(
            calls=self.calls,
            paths=self.visits,
            cells=len(self.cache),
            updates=self.updates,
            products=self.products,
            divisions=self.divisions,
        )
