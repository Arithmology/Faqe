"""Portable replay of an 11-by-18 array, in the archive's column-major order."""

from functools import lru_cache
from struct import iter_unpack

from .datasets import lattice
from .optimization import candidates


@lru_cache(maxsize=2048)
def patterns(available):
    return [s for s in range(2048) if not (s & ~available or s & (s << 1))]


def optimum(columns):
    dp = {0: 0}
    for col in columns:
        dp = {
            s: s.bit_count()
            + max(
                value for t, value in dp.items() if not (s & (t | (t << 1) | (t >> 1)))
            )
            for s in patterns(col)
        }
    return max(dp.values())


def _sites(cols):
    ids = {}
    edges = []
    for c, col in enumerate(cols):
        for r in range(11):
            if (col >> r) & 1:
                i = len(ids)
                ids[c, r] = i
                for pos in ((c, r - 1), (c - 1, r - 1), (c - 1, r), (c - 1, r + 1)):
                    if pos in ids:
                        edges.append((ids[pos], i, 1.0))
    return ids, edges


def _repair(sites, proposed):
    forbidden = set()
    count = 0
    for take in (True, False):
        for c, r in sites:
            if ((c, r) in proposed) == take and (c, r) not in forbidden:
                count += 1
                forbidden.update((c + i, r + j) for i in (-1, 0, 1) for j in (-1, 0, 1))
    return count


def records(i):
    for j, row in enumerate(iter_unpack("<36H", lattice(i).read_bytes())):
        cols, measured = row[:18], row[18:]
        if not any(cols):
            continue
        sites, edges = _sites(cols)
        bits = candidates(len(sites), edges, 20261217 + 1000000 * i + j, 1)[0]
        proposal = {p for p, v in sites.items() if bits[v]}
        hw = {(c, r) for c, r in sites if (measured[c] >> r) & 1}
        yield (
            optimum(cols),
            _repair(sites, proposal),
            _repair(sites, hw),
            _repair(sites, set()),
        )
