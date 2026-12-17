import numpy as np

try:
    from math import fma
except ImportError:  # Python 3.11 and 3.12 on Linux and macOS
    from ctypes import CDLL, c_double

    fma = CDLL(None).fma
    fma.argtypes = [c_double, c_double, c_double]
    fma.restype = c_double


def density(v, w, b):
    return np.argsort(-v / np.maximum((w / b[:, None]).sum(0), 1e-12), kind="stable")


def repair(x, v, w, b):
    out = np.zeros_like(x)
    avail = np.tile(b, (len(x), 1))
    order = density(v, w, b)
    for take in [1, 0]:
        for i in order:
            good = (x[:, i] == take) & (avail >= w[:, i]).all(axis=1)
            avail -= good[:, None] * w[:, i]
            out[good, i] = 1
    assert (out @ w.T <= b).all()
    return out


def metrics(x, v, w, b):
    raw_feas = (x @ w.T <= b).all(axis=1)
    y = repair(x, v, w, b)
    scores = y @ v
    idx = int(scores.argmax())
    return dict(
        best=int(scores[idx]),
        raw_best=int((x[raw_feas] @ v).max(initial=0)),
        raw_valid=int(raw_feas.sum()),
        mean=float(scores.mean()),
        answer=y[idx].tolist(),
        unique=len(np.unique(np.packbits(x, axis=1), axis=0)),
    )


def inputs(f):
    t = list(map(int, f.read_text().split()))
    n, m, opt = t[:3]
    return (
        np.array(t[3 : n + 3]),
        np.array(t[3 + n : -m]).reshape(m, n),
        np.array(t[-m:]),
        opt,
    )


def overlaps(w, b):
    # A one-ulp change can break a tie in the forest and shift all later draws.
    # Fix the row order and rounding instead of depending on the BLAS kernel.
    columns = (w / b[:, None]).T.tolist()
    edges = []
    for u, left in enumerate(columns):
        for j in range(u + 1, len(columns)):
            weight = 0.0
            for x, y in zip(left, columns[j], strict=True):
                weight = fma(x, y, weight)
            if weight > 0:
                edges.append((u, j, weight))
    return edges


def knapsack(v, w, b, seed, shots, *, native=False, method="parity"):
    from .optimization import candidates

    edges = overlaps(w, b)
    return metrics(
        candidates(len(v), edges, seed, shots, native=native, method=method), v, w, b
    )
