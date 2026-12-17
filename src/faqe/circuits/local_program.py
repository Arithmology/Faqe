"""A gate program with two complex numbers per one-wire transfer.

A transfer (a,b) denotes [[a,-conj(b)],[b,conj(a)]]. A ZZ interaction
uses one diagonal pair. The initial register is the computational zero.
"""

import math
import re
from dataclasses import dataclass

import numpy as np


@dataclass(frozen=True, slots=True)
class Wire:
    q: int
    a: complex
    b: complex


@dataclass(frozen=True, slots=True)
class Parity:
    q: int
    other: int
    d: complex


@dataclass(frozen=True, slots=True)
class Circuit:
    n: int
    ops: tuple
    measure: tuple
    gates: int

    @property
    def pairs(self):
        return sum(isinstance(op, Parity) for op in self.ops)

    @property
    def slots(self):
        return len(self.ops) * 2 - self.pairs

    def tensors(self):
        """Control-bit copy plus a diagonal phase. No global Walsh expansion."""
        last = list(range(self.n))
        ts = [((i,), np.array([1.0, 0.0]), -1) for i in last]
        pending = [None] * self.n
        idx = self.n
        for op in self.ops:
            if isinstance(op, Wire):
                a, b = op.a, op.b
                pending[op.q] = np.array([[a, -b.conjugate()], [b, a.conjugate()]])
                continue
            d = op.d
            i, j = op.q, op.other
            # The virtual bit equals the control's outgoing path bit.
            # Its assignment is forced. The target reads it as a phase.
            a = pending[i].T[:, :, None] * np.eye(2)
            b = pending[j].T[:, :, None] * np.array(
                [[d, d.conjugate()], [d.conjugate(), d]]
            )
            ts.extend(
                [((last[i], idx, idx + 2), a, -1), ((last[j], idx + 1, idx + 2), b, -1)]
            )
            last[i], last[j] = idx, idx + 1
            pending[i] = pending[j] = None
            idx += 3
        ts.extend(((last[i],), pending[i], self.measure[i]) for i in range(self.n))
        return ts


def parse(n, qasm):
    if type(n) is not int or n < 1:
        raise ValueError("Invalid register size")
    pending = [(1 + 0j, 0j)] * n
    wires = {}
    ops = []
    count = 0

    def flush(i):
        ops.append(Wire(i, *pending[i]))
        pending[i] = (1 + 0j, 0j)

    for line in qasm.splitlines():
        line = line.split("//")[0].strip()
        if not line or line.startswith(("OPENQASM", "include", "qreg", "creg")):
            continue
        qs = list(map(int, re.findall(r"\[(\d+)\]", line)))
        if (
            not qs
            or min(qs) < 0
            or max(qs) >= n
            or set(qs[:1] if line.startswith("measure") else qs) & wires.keys()
        ):
            raise ValueError("Invalid qubit or operation after measurement")
        i = qs[0]
        if line.startswith("measure"):
            if len(qs) != 2:
                raise ValueError("Malformed measurement")
            wires[i] = qs[1]
            continue
        args = [] if line.startswith("ZZ ") else re.findall(r"\(([^()]*)\)", line)
        if args:
            values = [a.strip() for a in args[0].split(",")]
            if not all(a.endswith("*pi") for a in values):
                raise ValueError("Angles must be multiples of pi")
            args = [math.pi * float(a[:-3]) for a in values]
        if not args and not line.startswith("ZZ "):
            raise ValueError("Expected angle")
        theta = math.pi / 2 if not args else args[0]
        c, s = math.cos(theta / 2), math.sin(theta / 2)
        count += 1
        if line.startswith(("RZZ(", "ZZ ")):
            if len(qs) != 2 or i == qs[1] or len(args) > 1:
                raise ValueError("Bad parity gate")
            j = qs[1]
            flush(i)
            flush(j)
            ops.append(Parity(i, j, complex(c, -s)))
        else:
            if len(qs) != 1:
                raise ValueError("Bad one-qubit gate")
            a, b = pending[i]
            if line.startswith("rz(") and len(args) == 1:
                p, q = complex(c, -s), 0j
            elif line.startswith("U1q(") and len(args) == 2:
                p, q = (
                    complex(c),
                    complex(s * math.sin(args[1]), -s * math.cos(args[1])),
                )
            else:
                raise ValueError("Unsupported instruction")
            pending[i] = p * a - q.conjugate() * b, q * a + p.conjugate() * b
    if sorted(wires.values()) != list(range(n)):
        raise ValueError("Expected a complete measurement permutation")
    for i in range(n):
        flush(i)
    return Circuit(n, tuple(ops), tuple(wires[i] for i in range(n)), count)
