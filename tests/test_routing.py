"""Feed exactly the earlier test sequences to the in-place batch operator."""

import hashlib
import json
import random
import sys
from array import array
from pathlib import Path

import numpy as np

from faqe.batch import consume, requests


def spread(v):
    v = (v & 255) | ((v >> 8) << 16)
    v = (v & 0x000F000F) | ((v & 0x00F000F0) << 4)
    return (v & 0x03030303) | ((v & 0x0C0C0C0C) << 2)


def check_words(words):
    # The validation dictionary exists only outside the in-place operator.
    rows = requests(words)
    answers, distinct = consume(rows)
    assert np.array_equal(rows["position"], np.arange(len(words)))
    first = {}
    for i, w in enumerate(words):
        assert answers[i] == first.setdefault(w, i) + 0.125
    assert distinct == len(first)
    return distinct


def random_test(name):
    old = json.loads(
        (Path(__file__).parent / "reference" / (name + ".json")).read_text()
    )
    rng = random.Random(old["seed"])
    digest = hashlib.sha256()
    hits = 0
    witnesses = {(c["stream"], c["at"]): c["words"][-1] for c in old["witnesses"]}
    for j in range(10000):
        words = array("I", (rng.getrandbits(32) for i in range(840)))
        hits += 840 - check_words(words)
        for i in range(840):
            if (j, i) in witnesses:
                assert witnesses.pop((j, i)) == words[i]
        if sys.byteorder == "big":
            words.byteswap()
        digest.update(words)
    assert digest.hexdigest() == old["words_sha256"] and not witnesses
    return dict(
        seed=old["seed"],
        inputs=digest.hexdigest(),
        streams=10000,
        requests=8400000,
        hits=hits,
        unserved=0,
        conflicts_replayed=old["old_events"],
    )


def test_routing():
    logs = []
    for name, f in [
        ("consecutive", lambda i: i),
        ("left fixed", lambda i: spread(i) << 2),
        ("right fixed", spread),
        ("Gray code", lambda i: i ^ (i >> 1)),
        ("equal halves", lambda i: spread(i) * 5),
    ]:
        keys = [f(i) for i in range(65536)]
        assert check_words(keys + keys[::-1]) == 65536
        logs.append([name, len(keys), len(keys)])
    extras = [[], [0], [0xFFFFFFFF] * 8192, [0, 0xFFFFFFFF] * 4096]
    for v in extras:
        assert check_words(v) == len(set(v))
    for seed in ("original", "second"):
        random_test(seed)
