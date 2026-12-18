import json
import random
import shutil
import subprocess
import sys
from itertools import product

import numpy as np
import pytest

import faqe
from faqe.benchmarks import TASKS
from faqe.circuits.exact import sample
from faqe.datasets import DATA, fetch
from faqe.knapsack import inputs
from faqe.optimization import candidates
from faqe.reference import exact_cut, exact_knapsack


def test_examples():
    catalog = faqe.catalog()
    examples = catalog["examples"]
    assert (
        set(examples)
        == set(TASKS)
        == set(catalog["schema"]["discriminator"]["mapping"])
    )
    answers = {k: faqe.solve(req) for k, req in examples.items()}
    json.dumps(answers, allow_nan=False)
    assert answers["maxcut"]["best"] == 6
    assert answers["knapsack"]["best"] == 14
    assert answers["spin"]["magnetization"][0] == pytest.approx(1)
    assert -110 < answers["nitrogen"]["energy_hartree"] < -108
    assert sum(answers["rcs"]["counts"].values()) == 100
    selected = answers["independent_set"]["answer"]
    assert all(v - u > 1 for u, v in zip(selected, selected[1:]))
    assert faqe.example("rcs") == answers["rcs"]


@pytest.mark.parametrize(
    "request_body",
    [
        dict(task="maxcut", n=True, edges=[]),
        dict(task="maxcut", n=4, edges=[[0, 4, 0]]),
        dict(task="knapsack", values=[5], weights=[[2]], capacity=[0]),
        dict(task="knapsack", values=[5], weights=[[2, 3]], capacity=[1]),
        dict(task="spin", times=[float("nan")]),
        dict(task="nitrogen", bond_angstrom=1.1, path="/tmp/untrusted"),
        dict(task="rcs", n=5, family="cycle"),
        dict(task="rcs", n=2, gates=[dict(q=0, other=0, d=[1, 0])]),
        dict(task="rcs", n=2, gates=[dict(q=2, a=[1, 0], b=[1, 0])]),
        dict(task="rcs", n=2, gates=[dict(q=1, a=[0, 0], b=[0, 0])]),
    ],
)
def test_bad_input(request_body):
    with pytest.raises(ValueError):
        faqe.solve(request_body)


def test_cli():
    p = subprocess.run(
        [sys.executable, "-m", "faqe", "solve"],
        input='{"task":"rcs","n":2,"gates":[{"q":0,"a":[0,0],"b":[1,0]}]}',
        capture_output=True,
        check=True,
        text=True,
    )
    assert json.loads(p.stdout)["counts"] == {"01": 100}


def test_truncated_cache(monkeypatch, tmp_path):
    monkeypatch.setenv("FAQE_CACHE", str(tmp_path))
    (tmp_path / "arb_ON_jobs.json").write_text("{}")
    with pytest.raises(ValueError, match="Checksum"):
        fetch("arb_ON_jobs.json")


def test_parity_and_optimum():
    rng = random.Random(741)
    for n in range(2, 11):
        edges = [
            (u, v, rng.choice([0, 1, -1, 2, -3]))
            for u in range(n)
            for v in range(u)
            if rng.random() < 0.5
        ]
        value, bits = exact_cut(n, edges)

        def score(row):
            return sum(w for u, v, w in edges if row[u] != row[v])

        assert score(bits) == value == max(map(score, product((0, 1), repeat=n)))
        if shutil.which("rustc"):
            kwargs = (n, edges, n, 131)
            assert np.array_equal(candidates(*kwargs), candidates(*kwargs, native=True))


def test_bundled_tasks():
    a = faqe.benchmark("maxcut")
    assert a["cases"] == 40 and a["reference"] == pytest.approx(1)
    assert a["local"] == pytest.approx(0.9939324664)
    assert a["hardware"] == pytest.approx(0.9011573274)
    for path in (DATA / "knapsack").glob("*.dat"):
        v, w, b, opt = inputs(path)
        assert exact_knapsack(v, w, b)[0] == opt
    b = faqe.benchmark("knapsack")
    assert b["cases"] == 12
    assert b["local"] == pytest.approx(0.9882814666)
    assert b["hardware"] == pytest.approx(0.9903636425)


def test_selected_scores_without_revisits():
    values = [0.0, 1.0, 4.0, 15.0]
    for j in range(20000):
        seen = set()

        def score(w):
            assert w not in seen
            seen.add(w)
            return values[w]

        out, info = sample(score, 4, 10289713 + j, 8, j % 5)
        assert info["calls"] == len(seen) <= 4
        assert list(info["selected"]) == [values[w] for w in out]
        assert 0 not in out


def test_dense_reduction():
    for family in ("pairs", "cycle", "clique"):
        result = faqe.solve(dict(task="rcs", family=family, n=128, shots=20))
        assert result["stats"]["paths"] == result["stats"]["calls"] == 0
        if family == "clique":
            assert set(result["counts"]) == {"0" * 128, "1" * 128}


def test_knapsack_overlap_rounding():
    from faqe.knapsack import overlaps

    _, weights, capacity, _ = inputs(DATA / "knapsack/pet6.dat")
    table = {(u, v): w for u, v, w in overlaps(weights, capacity)}
    assert table[0, 5].hex() == "0x1.2c8e2d3cf07b0p-7"
