"""One exact clipped sampler. Limit uniform swaps, then tighten a residual bound."""

import math
import random
from array import array
from bisect import bisect_left

from .ordered import weights

MASK = (1 << 32) - 1


class Remaining:
    """Only non-identity positions of the unconsumed suffix, sorted by position."""

    def __init__(self, size, budget):
        self.size = size
        self.i = self.used = self.peak = 0
        self.rows = array("Q", [0]) * budget
        self.view = memoryview(self.rows)

    def pop(self, slot):
        at = bisect_left(self.rows, slot << 32, 0, self.used)
        if at == self.used or self.rows[at] >> 32 != slot:
            return slot
        word = self.rows[at] & MASK
        self.used -= 1
        self.view[at : self.used] = self.view[at + 1 : self.used + 1]
        self.rows[self.used] = 0
        return word

    def choose(self, pos):
        i = self.i
        if not i <= pos < self.size or i >= len(self.rows):
            raise IndexError
        self.i += 1
        front = self.pop(i)
        if pos == i:
            return front
        result = self.pop(pos)
        at = bisect_left(self.rows, pos << 32, 0, self.used)
        self.view[at + 1 : self.used + 1] = self.view[at : self.used]
        self.rows[at] = (pos << 32) | front
        self.used += 1
        self.peak = max(self.peak, self.used)
        return result

    def suffix(self):
        at = 0
        while self.i < self.size:
            pos = self.i
            self.i += 1
            if at < self.used and self.rows[at] >> 32 == pos:
                yield self.rows[at] & MASK
                at += 1
            else:
                yield pos


def coin(rng, num, den):
    # Preserve the old 53-bit threshold stream. If the threshold straddles
    # a cell, condition on its exact remaining fraction using integer draws.
    roll = int(rng.random() * (1 << 53))
    gap = (num << 53) - roll * den
    return gap >= den or (gap > 0 and rng.randrange(den) < gap)


def sample(score, size, seed, count, budget=None):
    if not 1 <= size <= 1 << 32 or not 1 <= count <= MASK:
        raise ValueError("Invalid size or output count")
    width = max(1, (size - 1).bit_length())
    if budget is None:
        budget = min(size, 16 * (count + width))
    if not 0 <= budget <= size:
        raise ValueError("Invalid uniform prefix budget")
    deck = Remaining(size, budget)
    marks = random.Random(seed)
    event = random.Random(seed ^ (1 << 64))
    replace = random.Random(seed ^ (2 << 64))
    out = array("I", [0]) * count
    selected = array("d", [0.0]) * count
    done = 0
    repeats = 0
    s = 0
    unit = 1

    def get(word):
        nonlocal s, unit
        p = float(score(word))
        if not math.isfinite(p) or p < 0:
            raise ArithmeticError("Invalid weight")
        num, den = min(8.0, p).as_integer_ratio()
        if den > unit:
            s *= den // unit
            unit = den
        return num * (unit // den), p

    def result(tail):
        return out, dict(
            calls=deck.i,
            budget=budget,
            peak=deck.peak,
            prefix=min(deck.i, budget),
            old_outputs=repeats,
            tail=tail,
            selected=selected,
            workspace=8 * budget + 13 * count + 3 * 625 * 4,
        )

    while deck.i < budget:
        r = size - deck.i
        if s and coin(event, s, s + 8 * unit * r):
            repeats += 1
            done += 1
            if done == count:
                return result(False)
            continue
        pos = marks.getrandbits(width)
        if not deck.i <= pos < size:
            pos = deck.i + marks.randrange(r)
        word = deck.choose(pos)
        a, p = get(word)
        if coin(marks, a, 8 * unit):
            out[done] = word
            selected[done] = p
            done += 1
            if done == count:
                return result(False)
        s += a
        if a:
            for j in range(done, count):
                if replace.randrange(s) < a:
                    out[j] = word
                    selected[j] = p

    # Finalize the already guaranteed share of each remaining output.
    # This initialization is essential when the uniform stage was nonempty.
    if deck.i == size and not s:
        raise ValueError("All scores are zero")
    fixed = bytearray(count)
    pending = count - done
    bound = s + 8 * unit * (size - deck.i)
    for j in range(done, count):
        if s and event.randrange(bound) < s:
            fixed[j] = 1
            pending -= 1
    if not pending:
        return result(True)

    # The unconsumed positions, in their current order, need no more swaps.
    for word in deck.suffix():
        a, p = get(word)
        # No slot can resolve while every visited weight is zero.
        if not (s or a) and deck.i < size:
            continue
        fresh, old, scale = weights(s, a, size - deck.i + 1, 8 * unit)
        if not scale:
            raise ValueError("All scores are zero")
        for j in range(done, count):
            if fixed[j]:
                continue
            t = event.randrange(scale)
            if t < fresh + old:
                if t < fresh:
                    out[j] = word
                    selected[j] = p
                fixed[j] = 1
                pending -= 1
            elif a and (not s or replace.randrange(s + a) < a):
                out[j] = word
                selected[j] = p
        if not pending:
            return result(True)
        s += a
    raise AssertionError("Unresolved positive mass")
