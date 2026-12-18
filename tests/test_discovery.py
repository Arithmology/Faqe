"""Small independent dense circuits and exact classical controls."""

from itertools import product

import numpy as np
import pytest
from scipy.linalg import hadamard

import faqe
from faqe import discovery as alg


def test_boolean_polynomials_exhaustive():
    # Test every Boolean function of three inputs, including constants.
    for table in product((0, 1), repeat=8):
        result = faqe.solve(dict(task="polynomial_learning", table=table, degree=3))
        terms = result["terms"]
        assert terms == sorted(set(terms))
        assert tuple(sum(x & t == t for t in terms) % 2 for x in range(8)) == table
        if any(t.bit_count() == 3 for t in terms):
            with pytest.raises(ValueError):
                faqe.solve(dict(task="polynomial_learning", table=table, degree=2))


def test_simon_against_full_register():
    rng = np.random.default_rng(95123)
    for s in range(16):
        perm = rng.permutation(16)
        table = [int(perm[min(x, x ^ s)]) for x in range(16)]
        # |x>|0> -> |x>|f(x)> followed by H on the input.
        state = np.eye(16)[table] / 4
        expected = ((hadamard(16) @ state / 4) ** 2).sum(axis=1)
        # Test both sides of the scalar/vector dispatch and the exact CDF
        # order, including periods with non-adjacent set bits.
        for shots in (1, 63, 64, 4096):
            want = np.random.default_rng(s).choice(16, shots, p=expected)
            assert alg.simon(table, shots, s)["samples"] == want.tolist()
        result = faqe.solve(dict(task="simon", table=table, seed=s, shots=48))
        assert result["period"] == s
        assert all(expected[x] > 0 for x in result["samples"])
    assert faqe.solve(dict(task="simon", table=table, shots=1))["period"] is None


def test_group_partial_and_complete():
    for mask in range(32):
        table = [int(bool(x & mask)) for x in range(32)]
        result = faqe.solve(dict(task="group_testing", table=table, shots=64, seed=5))
        assert result["complete"]
        assert sum(1 << j for j in result["items"]) == mask
    partial = faqe.solve(dict(task="group_testing", table=[0] + [1] * 255, shots=1))
    assert not partial["complete"] and partial["items"] == []


def test_qae_full_reflections_and_inverse_qft():
    rng = np.random.default_rng(117)
    for good in ([], [2, 5], [1, 3, 7], list(range(8))):
        state = rng.normal(size=8)
        state /= np.linalg.norm(state)
        oracle = np.ones(8)
        oracle[good] = -1
        q = (2 * np.outer(state, state) - np.eye(8)) @ np.diag(oracle)
        for bits in (1, 3, 5):
            n = 1 << bits
            basis = np.arange(n)
            fourier = np.exp(-2j * np.pi * np.outer(basis, basis) / n) / n
            states = np.stack([np.linalg.matrix_power(q, k) @ state for k in basis])
            phase = (abs(fourier @ states) ** 2).sum(axis=1)
            truth = np.bincount(np.minimum(basis, n - basis), weights=phase)
            result = faqe.solve(
                dict(
                    task="amplitude_estimation",
                    amplitudes=state.tolist(),
                    good=good,
                    bits=bits,
                )
            )
            assert np.allclose(result["probabilities"], truth, atol=1e-12, rtol=0)
            assert result["estimate"] == pytest.approx(
                np.sin(np.pi * truth.argmax() / n) ** 2
            )


def test_walk_against_dense_reflections():
    # All sixteen possible sets of marked leaves. Heap order, root at 0.
    eye = np.eye(7)
    for marked in range(16):
        clauses = [
            [(-1 if x & 1 else 1), (-2 if x & 2 else 2)]
            for x in range(4)
            if not (marked >> x & 1)
        ]
        a = eye.copy()
        b = eye.copy()
        v = eye[0] + np.sqrt(2) * (eye[1] + eye[2])
        a -= 2 * np.outer(v, v) / 5
        for i in (1, 2):
            w = eye[i] + eye[2 * i + 1] + eye[2 * i + 2]
            b -= 2 * np.outer(w, w) / 3
        for i, x in enumerate((0, 2, 1, 3), 3):
            if not (marked >> x & 1):
                a[i, i] = -1
        zero = sum(np.linalg.matrix_power(b @ a, k) @ eye[0] for k in range(32)) / 32
        result = faqe.solve(dict(task="backtracking", clauses=clauses, n=2, bits=5))
        assert result["zero_phase_probability"] == pytest.approx(zero @ zero, abs=1e-12)
        if marked:
            assert marked >> result["assignment"] & 1
        else:
            assert result["status"] == "unknown" and result["assignment"] is None
    pruned = faqe.solve(dict(task="backtracking", n=5, clauses=[[1], [-1]]))
    assert pruned["nodes"] == 3 and pruned["assignment"] is None


@pytest.mark.parametrize(
    "data",
    [
        dict(task="simon", table=[0, 0, 1, 2]),
        dict(task="simon", table=[0, 0, 0, 1]),
        dict(task="simon", table=[0, 1, 2]),
        dict(task="polynomial_learning", table=[True, 1]),
        dict(task="group_testing", table=[0, 1, 1, 0]),
        dict(task="group_testing", table=[1, 1]),
        dict(task="amplitude_estimation", amplitudes=[0, 0], good=[0]),
        dict(task="amplitude_estimation", amplitudes=[1, 0], good=[1, 1]),
        dict(task="amplitude_estimation", amplitudes=[1, 0], good=[2]),
        dict(task="backtracking", n=4, clauses=[[0]]),
        dict(task="backtracking", n=4, clauses=[[5]]),
    ],
)
def test_bad_discovery_input(data):
    with pytest.raises(ValueError):
        faqe.solve(data)


def test_scope_and_controls():
    walk = faqe.benchmark("backtracking")
    assert walk["hardware"] is None and walk["local"] == walk["reference"] == 1.0
    assert walk["controls"]["detector_errors"] == 0
    assert walk["controls"]["unsatisfiable"] > 0
    poly = faqe.benchmark("polynomial_learning")
    assert poly["evidence"] == "special_case" and poly["cases"] == 1024
    assert poly["controls"]["local"] == poly["controls"]["reference"] == 1
    assert poly["controls"]["hardware"] is None
    groups = faqe.benchmark("group_testing")
    assert groups["evidence"] == "special_case" and groups["cases"] == 3
    assert groups["controls"]["hardware"] is None
    assert groups["controls"]["reference"] == 1
    assert 0.95 < groups["controls"]["local"] < 1


def test_group_spectrum_boundaries():
    # Compare every CDF jump, including a zero-mass zero bin.
    h = hadamard(64)
    for mask in range(64):
        oracle = np.array([1 - 2 * bool(x & mask) for x in range(64)])
        cdf = np.cumsum((h @ oracle / 64) ** 2)
        for u in set(cdf) | {0.0, 1.0}:
            for v in (float(u), float(np.nextafter(u, -np.inf))):
                if 0 <= v < 1:
                    assert alg._or_draw(mask, v) == np.searchsorted(
                        cdf, v, side="right"
                    )


def test_walk_shares_shapes_and_stops_at_terminal():
    walk = alg._Walk(12, [], 9)
    assert len(walk.states) == len(walk.shapes) == 12
    assert walk.sizes[walk.root[0]] == 8191
    assert not walk.series and not walk.probabilities
    prob = walk.probability(walk.root[0], 12)
    assert len(walk.series) == 12 and len(walk.probabilities) == 1
    assert prob == pytest.approx(0.9230949630464724, abs=1e-11)
    assert alg.backtracking(12, [], 9)["assignment"] == 0
    assert alg.backtracking(12, [[]], 9)["nodes"] == 1
    # The lowest precision cannot distinguish these two branches.
    short = alg._Walk(12, [], 1)
    assert short.probability(short.root[0], 12) == pytest.approx(24 / 25)
    assert not short.series
    tied = alg.backtracking(3, [[1, 2, 3]], 1)
    assert tied["branches"][0] == [0.8, 0.8]
    assert tied["assignment"] == 4


def test_analytic_phase_edges():
    for amplitudes, expected in (
        ([1.0, 0.0], 0.0),
        ([0.0, 1.0], 1.0),
        ([1e-300, 1e-300], 0.5),
    ):
        r = alg.amplitude_estimation(amplitudes, [1], 12)
        assert r["estimate"] == pytest.approx(expected)
        assert sum(r["probabilities"]) == 1
    rng = np.random.default_rng(16)
    for bits in (1, 3, 6, 9, 12):
        # Independent coherent rotation with Fourier readout, including off-grid peaks.
        size = 1 << bits
        for t in (
            0.00001,
            np.pi / 4 + 1e-10,
            rng.uniform(0, np.pi / 2),
            np.pi / 2 - 1e-9,
        ):
            u = np.array([np.cos(t), np.sin(t)])
            angles = (1 + 2 * np.arange(size)) * t
            history = np.stack((np.cos(angles), np.sin(angles)), axis=1)
            probs = (np.abs(np.fft.fft(history, axis=0) / size) ** 2).sum(axis=1)
            k = np.arange(size)
            expected = np.bincount(np.minimum(k, size - k), weights=probs)
            result = alg.amplitude_estimation(u, [1], bits)
            assert np.allclose(result["probabilities"], expected, atol=1e-11, rtol=0)
