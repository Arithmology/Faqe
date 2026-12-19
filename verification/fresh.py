"""Fresh Rust contraction against independent H2 probabilities and Python."""

import argparse
import gzip
import json
import math
import platform
import random
import statistics
import sys
from pathlib import Path
from unittest.mock import patch

from standalone import process

from faqe.circuits import archive
from faqe.circuits.exact import sample
from faqe.datasets import fetch

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/release/examples/rcs-audit"
TRACES = ROOT / f"verification/rcs-{platform.machine()}.json.gz"


def source(n):
    return json.loads(fetch(f"RCS_N{n}_Experiment_10Circuits.json").read_text())


def subset(n, i, words):
    # Reuse the frozen parser, factorization and numerical engine. Score only
    # the explicit words in this probe rather than drawing a second sample.
    def select(engine, size, seed, count):
        return [], {"calls": len(words), "selected": [float(engine(w)) for w in words]}

    with patch.object(archive, "sample", select):
        (row,) = archive.circuits(n, indices=[i])
    print(json.dumps({"mean": row["local"] + 1, "seconds": row["seconds"]}))


def paired(n, i, words, pairs):
    # Separate children so each peak includes the full cost of preparation.
    arg = ",".join(map(str, words))
    cmds = {
        "python": [sys.executable, Path(__file__), "--reference", str(n), str(i), arg],
        "rust": [BINARY, n, i, arg],
    }
    rng = random.Random(8227)
    results = []
    for _ in range(pairs):
        row = {}
        values = {}
        for name in rng.sample(list(cmds), 2):
            values[name], row[name] = process(cmds[name])
        ref = values["python"]["mean"]
        test = statistics.mean(p for _, p in values["rust"]["inputs"])
        assert abs(test - ref) <= tolerance(n, ref), (test, ref)
        results.append(row)
    summary = {
        k: {name: statistics.median(r[name][k] for r in results) for name in cmds}
        for k in ["wall", "cpu", "peak_rss"]
    }
    return dict(pairs=results, summary=summary)


def tolerance(n, p):
    return 1e-10 if n <= 20 else 1e-5 + 5e-6 * abs(p)


def verify(t, run):
    n = t["row"]["n"]
    row = run["row"]
    assert row["n"] == n and row["index"] == t["row"]["index"]
    assert len(run["inputs"]) == row["calls"] == len(t["inputs"])
    assert len({w for w, _ in run["inputs"]}) == row["calls"]
    assert abs(t["row"]["hardware"] - row["hardware"]) < 1e-10
    errors = []
    for (w, p), (old, q) in zip(run["inputs"], t["inputs"], strict=True):
        assert w == old and math.isfinite(p) and p >= 0
        assert abs(p - q) <= tolerance(n, q), (n, row["index"], w, p, q)
        errors.append(abs(p - q))

    def draws(inputs):
        stream = iter(inputs)

        def value(word):
            expected, p = next(stream)
            assert word == expected
            return p

        w, stats = sample(value, t["size"], t["seed"], t["count"])
        assert next(stream, None) is None
        return list(w), list(stats["selected"])

    words, selected = draws(run["inputs"])
    assert words == row["words"] and selected == row["selected"]
    assert abs(row["local"] - (statistics.mean(selected) - 1)) < 1e-10
    prior, old_scores = draws(t["inputs"])
    assert abs(statistics.mean(old_scores) - 1 - t["row"]["local"]) < 1e-10
    changed = sum(x != y for x, y in zip(words, prior, strict=True))
    if n >= 20:
        assert changed == 0
    return dict(max_error=max(errors), changed=changed, previous=t["row"]["local"])


def audit(i, directory, quick, pairs):
    directory.mkdir(exist_ok=True, parents=True)
    with gzip.open(TRACES) as f:
        traces = {v["row"]["n"]: v for v in json.load(f) if v["row"]["index"] == i}
    for n in range(12, 33, 4):
        # A published word does not generally occur in the sampler's requests.
        data = source(n)
        probs = data["bitstring_probs"][str(i)]
        word = next(iter(probs))
        expected = probs[word] * (1 << n)
        result, _ = process([BINARY, n, i, str(int(word, 2))])
        got = result["inputs"][0][1]
        assert abs(expected - got) <= max(1e-8, tolerance(n, expected)), (
            n,
            i,
            got,
            expected,
        )
        print(
            "Published probability", n, i, expected, got, result["engine"], flush=True
        )
        if quick and n > 20:
            continue
        run, timing = process([BINARY, n, i])
        run["metrics"] = timing
        run["control"] = {"word": word, "expected": expected, "actual": got}
        path = directory / f"{n}-{i}.json"
        path.write_text(json.dumps(run, allow_nan=False))
        run["check"] = verify(traces[n], run)
        print(n, i, run["check"], timing, flush=True)
        if pairs:
            count = {12: 100, 16: 100, 20: 50, 24: 10, 28: 4, 32: 1}[n]
            words = list(map(lambda w: int(w, 2), list(probs)[:count]))
            run["probe"] = paired(n, i, words, pairs)
            run["probe"]["count"] = len(words)
            print("Paired", n, i, run["probe"]["summary"], flush=True)
        path.write_text(json.dumps(run, allow_nan=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference", nargs=3)
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--pairs", type=int, default=0)
    parser.add_argument("--index", type=int, default=0)
    parser.add_argument("--out", type=Path, default=Path("fresh"))
    args = parser.parse_args()
    if args.reference:
        n, i, words = args.reference
        subset(int(n), int(i), list(map(int, words.split(","))))
    else:
        audit(args.index, args.out, args.quick, args.pairs)
