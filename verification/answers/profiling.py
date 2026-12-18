"""Measure setup, steady execution, variable order, and sampled native hot spots."""

import argparse
import cProfile
import ctypes as ct
import hashlib
import json
import platform
import pstats
import random
import re
import subprocess
import sys
import tracemalloc
from collections import Counter
from pathlib import Path
from statistics import median
from time import perf_counter_ns

import run

HERE = Path(__file__).parent
P = ct.c_void_p
U = ct.c_uint
FLAGS = ["-std=c++17", "-O3", "-march=native", "-ffp-contract=off", "-fPIC"]


def build(dest):
    binary = dest / "kernels.so"
    obj = dest / "kernels.o"
    tracer = dest / "sampler.so"
    subprocess.run(
        ["c++", *FLAGS, "-g", "-fstack-usage", "-c", HERE / "kernels.cpp", "-o", obj],
        check=True,
    )
    subprocess.run(["c++", "-shared", obj, "-o", binary], check=True)
    subprocess.run(
        ["c++", *FLAGS, "-shared", "-pthread", HERE / "sample.cpp", "-o", tracer],
        check=True,
    )
    if sys.platform == "darwin":
        subprocess.run(["dsymutil", binary], check=True)
    asm = subprocess.check_output(
        ["objdump", "-d", "-l", "--no-show-raw-insn", binary], text=True
    )
    (dest / "assembly.txt").write_text(asm)
    sites = {}
    line = "external"
    for entry in asm.splitlines():
        if m := re.search(r"/([^/ ]+):(\d+)", entry):
            line = f"{m[1]}:{m[2]}"
        if m := re.match(r"\s*([0-9a-f]+):\s+([^\s]+)", entry):
            sites[int(m[1], 16)] = (line, m[2])
    sampler = ct.CDLL(str(tracer))
    sampler.cycle_orders.argtypes = [P, P, U, U, U, U, P]
    sampler.cycle_orders.restype = None
    sampler.sample_kernel.argtypes = [P, P, U, U, P, P, U]
    return ct.CDLL(str(binary)), sampler, sites


def setup():
    profile = cProfile.Profile()
    profile.enable()
    rows = list(run.workloads())
    profile.disable()
    stats = pstats.Stats(profile).strip_dirs().stats
    hot = sorted(stats.items(), key=lambda x: -x[1][2])[:20]
    return rows, [
        dict(where=f"{k[0]}:{k[1]} {k[2]}", calls=v[1], own_ms=round(1000 * v[2], 4))
        for k, v in hot
    ]


def probe(sampler, sites, name, rows, fn, out):
    rng = random.Random(74193)
    count = len(rows)
    copies = min(64, 8192 // count)
    grouped = []
    for _ in range(copies):
        rng.shuffle(rows)
        grouped.append(list(rows))
    table = (run.Input * (copies * count))(
        *(run.Input(x.ctypes.data, len(x), n) for order in grouped for x, n, _ in order)
    )
    stride = ct.sizeof(run.Input) * count
    dst = out.ctypes.data
    for i, order in enumerate(grouped):
        fn(ct.cast(ct.byref(table, i * stride), ct.POINTER(run.Input)), count, 1, dst)
        run.check(name, order, out)

    def duration(reps, cycle):
        start = perf_counter_ns()
        sampler.cycle_orders(
            fn, table, stride if cycle else 0, count, copies, reps, dst
        )
        return perf_counter_ns() - start

    reps = 1
    while duration(reps, False) < 1000000:
        reps *= 2
    measured = {False: [], True: []}
    for _ in range(7):
        for cycle in rng.sample([False, True], 2):
            measured[cycle].append(duration(reps, cycle) / (reps * copies * count))
    fixed, rotated = map(median, measured.values())
    offsets = (ct.c_uint32 * 1024)()
    # Sampling is independent of every reported timing.
    calls = max(1, int(190000000 / (fixed * count)))
    hits = sampler.sample_kernel(fn, table, count, calls, dst, offsets, len(offsets))
    if hits <= 0:
        raise RuntimeError(f"No native samples for {name}")
    run.check(name, grouped[0], out)
    points = Counter(offsets[:hits])
    lines = Counter()
    for addr, freq in points.items():
        lines[sites.get(addr, ("external", ""))[0]] += freq
    return dict(
        fixed_ns=fixed,
        rotating_ns=rotated,
        fixed_rounds_ns=measured[False],
        rotating_rounds_ns=measured[True],
        samples=hits,
        lines=dict(lines.most_common()),
        instructions={
            hex(a): [sites.get(a, ("external", "?"))[1], f]
            for a, f in points.most_common(12)
        },
    )


def main():
    if not __debug__ or sys.byteorder != "little":
        raise RuntimeError("Enable checks on a supported little-endian host")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--division-free", action="store_true")
    args = parser.parse_args()
    if args.division_free and platform.machine() != "arm64":
        parser.error("--division-free requires ARM64")
    dest = args.destination.resolve()
    dest.mkdir(exist_ok=True, parents=True)
    lib, sampler, sites = build(dest)
    # First pass reads the archive cache and times formation of each cohort.
    # Fetch archives once before timing setup so network latency is excluded.
    for _ in run.workloads():
        pass
    times = {}
    for _ in range(7):
        begin = perf_counter_ns()
        for label, _, _, _ in run.workloads():
            times.setdefault(label, []).append((perf_counter_ns() - begin) / 1e6)
            begin = perf_counter_ns()
    prep = {k: median(v) for k, v in times.items()}
    rows, hot = setup()
    tracemalloc.start()
    list(run.workloads())
    peak = tracemalloc.get_traced_memory()[1]
    tracemalloc.stop()
    results = {}
    for label, name, batch, refs in rows:
        cases, funcs, output = run.prepare(
            lib, label, name, batch, refs, args.division_free
        )
        fingerprint = hashlib.sha256()
        for x, n, _ in cases:
            fingerprint.update(bytes([n]))
            fingerprint.update(x.tobytes())
        results[label] = dict(
            rows=len(cases),
            bytes=sum(x.nbytes for x, _, _ in cases),
            sha256=fingerprint.hexdigest(),
            methods={
                m: probe(sampler, sites, name, cases.copy(), fn, output)
                for m, fn in funcs.items()
            },
        )
    model = (
        subprocess.check_output(
            ["sysctl", "-n", "machdep.cpu.brand_string"], text=True
        ).strip()
        if sys.platform == "darwin"
        else next(
            line.split(":", 1)[1].strip()
            for line in Path("/proc/cpuinfo").read_text().splitlines()
            if line.startswith("model name")
        )
    )
    report = dict(
        cpu=model,
        arch=platform.machine(),
        division_free=args.division_free,
        setup_ms=prep,
        setup_rounds_ms=times,
        formation_peak=peak,
        setup_hot=hot,
        cohorts=results,
    )
    (dest / "profile.json").write_text(json.dumps(report, indent=2))
    print(model, round(sum(prep.values()), 2), peak)


if __name__ == "__main__":
    main()
