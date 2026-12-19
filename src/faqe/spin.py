import numpy as np

from . import _kernels


def simulation(n, times):
    """Propagate the independent Majorana rotation blocks in the even sector."""
    return np.asarray(_kernels.spin(n, times.tolist()))


def exact(n, times):
    k = (np.arange(n) * 2 + 1) * np.pi / n
    eps = 2 * (0.2 - np.cos(k))
    g = 2 * np.sin(k)
    e = np.hypot(eps, g)
    return ((eps**2 + g**2 * np.cos(2 * np.outer(times, e))) / e**2).mean(axis=1)
