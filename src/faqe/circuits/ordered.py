"""One fixed traversal, with exact integer transition probabilities for binary64 scores."""

import math
import random
from array import array


def weights(s, a, r, cap):
    # r includes the incoming word. Unresolved slots have mass r*cap/(s+r*cap).
    before = s + r * cap
    after = before + a - cap
    return a * before, s * (cap - a), r * cap * after


def ordered(score, size, seed, count):
    if not 1 <= size <= 1 << 32 or not 1 <= count <= 0xFFFFFFFF:
        raise ValueError
    rng = random.Random(seed)
    out = array("I", [0]) * count
    done = bytearray(count)
    pending = count
    s = 0
    unit = 1
    for word in range(size):
        p = float(score(word))
        if not math.isfinite(p) or p < 0:
            raise ArithmeticError("Invalid weight")
        num, den = min(8.0, p).as_integer_ratio()
        if den > unit:
            s *= den // unit
            unit = den
        a = num * (unit // den)
        fresh, old, scale = weights(s, a, size - word, 8 * unit)
        if not scale:
            raise ValueError("All scores are zero")
        for i in range(count):
            if done[i]:
                continue
            t = rng.randrange(scale)
            if t < fresh + old:
                if t < fresh:
                    out[i] = word
                done[i] = 1
                pending -= 1
            elif a and (not s or rng.randrange(s + a) < a):
                out[i] = word
        if not pending:
            return out, word + 1
        s += a
    raise AssertionError("Unresolved positive mass")
