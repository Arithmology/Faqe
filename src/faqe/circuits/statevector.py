"""Pack disjoint gate groups for a local Metal simulator. Hardware values only enter the scoring path."""

import math
import re
import struct
import subprocess
import time

import numpy as np

from ..native import executable


def compile_qasm(text, n):
    ops = []
    measure = {}
    for line in text.splitlines():
        if not line or line.startswith(("OPENQASM", "include", "qreg", "creg")):
            continue
        wires = tuple(map(int, re.findall(r"\[(\d+)\]", line)))
        if line.startswith("measure"):
            measure[wires[1]] = wires[0]
            continue
        assert not set(wires) & set(measure.values())
        if line.startswith("ZZ "):
            theta = math.pi / 2
        else:
            args = re.search(r"\((.+?)\)", line).group(1).split(",")
            assert all(t.endswith("*pi") for t in args)
            theta = float(args[0][:-3]) * math.pi
        c, s = math.cos(theta / 2), math.sin(theta / 2)
        if line.startswith("U1q"):
            phi = float(args[1][:-3]) * math.pi
            ops.append((wires, 1, c, s * math.sin(phi), -s * math.cos(phi)))
        else:
            assert line.startswith(("rz(", "RZZ(", "ZZ "))
            ops.append((wires, 0, c, s, 0))
    assert sorted(measure) == sorted(measure.values()) == list(range(n))
    # A two-body phase is diagonal and can use arbitrary indices. Only rotations
    # require the partner amplitude to be present in the same 256-lane tile.
    passes = []
    while ops:
        tile = []
        picked = []
        after = []
        blocked = set()
        for o in ops:
            wires, m, *_ = o
            if blocked.intersection(wires) or (
                m and len(tile) == 8 and wires[0] not in tile
            ):
                blocked.update(wires)
                after.append(o)
                continue
            if m and wires[0] not in tile:
                tile.append(wires[0])
            picked.append(o)
        assert picked
        tile.extend(i for i in range(n) if i not in tile)
        buf = bytearray(struct.pack("<I", len(picked)) + bytes(tile))
        for wires, m, c, y, z in picked:
            mask = sum(1 << j for j in wires)
            flip = (1 << tile.index(wires[0])) if m else 0
            buf.extend(struct.pack("<IIfff", mask, flip, c, y, z))
        passes.append(buf)
        ops = after
    return struct.pack("<II", n, len(passes)) + b"".join(passes), [
        measure[i] for i in range(n)
    ]


def phys(s, m, rev):
    return sum(int(x) << i for x, i in zip(s[::-1] if rev else s, m))


def run(n, j, d):
    t, c = time.perf_counter(), time.process_time()
    q = d["qasm_rebased" if n == 12 else "qasm_compiled"][j]
    data, m = compile_qasm(q, n)
    # List probe positions separately, with no supplied probability values.
    observed = d["exp_results"][j]["c"]
    queries = [phys(s, m, rev) for rev in (False, True) for s in observed]
    stream = data + struct.pack("<200I", *queries)
    proc = subprocess.run(
        [executable("metal"), str(n * 100 + int(j))],
        input=stream,
        stdout=subprocess.PIPE,
        timeout=420,
        check=True,
    )
    wall = time.perf_counter() - t
    lines = proc.stdout.decode().splitlines()
    norm, gpu, bytes_, rss, childcpu = map(float, lines[0].split())
    prob = np.array([float(w) for w in lines[1].split()]).reshape(2, 100) / norm
    obsprob = np.array([d["bitstring_probs"][j][s] for s in observed])
    err = np.mean(abs(prob - obsprob), axis=1) * 2**n
    assert abs(norm - 1) < 0.01 and min(err) < 0.02
    rev = 1
    assert err[rev] < 0.02
    samples = [
        (int(line.split()[0]), float(line.split()[1]) / norm) for line in lines[2:]
    ]
    assert len(samples) == len(observed) == 100

    def output(k):
        bits = "".join(str((k >> i) & 1) for i in m)
        return bits[::-1] if rev else bits

    return dict(
        n=n,
        index=int(j),
        wall=wall,
        cpu=time.process_time() - c + childcpu,
        gpu=gpu,
        bytes=bytes_,
        rss=rss,
        normalization=norm,
        order=rev,
        probe_mae=float(min(err)),
        max_error=float(max(abs(prob[rev] - obsprob)) * 2**n),
        local_xeb=float(np.mean([p for k, p in samples]) * 2**n - 1),
        hardware_xeb=float(obsprob.mean() * 2**n - 1),
        samples=[(output(k), p) for k, p in samples],
    )
