import numpy as np


def simulation(n, times):
    # Jordan-Wigner covariance evolution in the rotated basis. Start with all spins up.
    a = np.zeros((2 * n, 2 * n))
    c = np.zeros_like(a)
    for i in range(n):
        c[2 * i, 2 * i + 1] = 1.0
        a[2 * i, 2 * i + 1] = 0.4
        a[2 * i + 1, (2 * i + 2) % (2 * n)] = 2 if i < n - 1 else -2
    a -= a.T.copy()
    c -= c.T.copy()
    w, v = np.linalg.eigh(1j * a)
    rot = ((v[None] * np.exp(-1j * times[:, None, None] * w)) @ v.conj().T).real
    assert np.max(abs(rot @ rot.transpose(0, 2, 1) - np.eye(2 * n))) < 1e-10
    return np.einsum("tij,tij->t", rot[:, ::2, :] @ c, rot[:, 1::2, :]) / n


def exact(n, times):
    k = (np.arange(n) * 2 + 1) * np.pi / n
    eps = 2 * (0.2 - np.cos(k))
    g = 2 * np.sin(k)
    e = np.hypot(eps, g)
    return ((eps**2 + g**2 * np.cos(2 * np.outer(times, e))) / e**2).mean(axis=1)
