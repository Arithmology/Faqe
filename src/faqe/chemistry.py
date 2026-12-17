import itertools
from contextlib import nullcontext

import numpy as np
from pyscf import ao2mo, lib
from pyscf.fci import selected_ci
from pyscf.tools import fcidump


def choose(data, limit=160):
    m = data["NORB"]
    count = data["NELEC"] // 2
    assert (m, count) == (16, 5)
    eri = ao2mo.restore(1, data["H2"], m)
    # Choose single spin excitations and the strongest same-spin doubles
    # according to their coupling divided by an orbital energy difference.
    eps = np.diag(data["H1"]).copy()
    for i in range(count):
        eps += 2 * np.diag(eri[:, :, i, i]) - np.diag(eri[:, i, i, :])
    occ = range(count)
    empty = range(count, m)
    hf = (1 << count) - 1
    singles = [hf ^ (1 << i) ^ (1 << a) for i in occ for a in empty]
    doubles = []
    for i, j in itertools.combinations(occ, 2):
        for a, b in itertools.combinations(empty, 2):
            amp = abs(eri[a, i, b, j] - eri[b, i, a, j]) / (
                0.01 + abs(eps[i] + eps[j] - eps[a] - eps[b])
            )
            doubles.append((amp, hf ^ (1 << i) ^ (1 << j) ^ (1 << a) ^ (1 << b)))
    strings = np.array(
        sorted(
            ([hf] + singles + [v for amp, v in sorted(doubles, reverse=True)])[:limit]
        ),
        dtype=np.int64,
    )
    assert len(set(strings)) == limit and all(
        int(v).bit_count() == count for v in strings
    )
    return strings


def calculate(data):
    d = data
    s = choose(d)
    f = selected_ci.SelectedCI()
    f.verbose = 0
    e, vec = f.kernel_fixed_space(
        d["H1"],
        d["H2"],
        16,
        (5, 5),
        (s, s),
        tol=1e-9,
        max_cycle=140,
        max_space=22,
        ecore=d["ECORE"],
    )
    if not f.converged or not np.isclose(np.linalg.norm(vec), 1):
        raise ArithmeticError("Selected CI did not converge")
    return {"energy_hartree": float(e), "configurations": len(s) ** 2}


def nitrogen(bond, path=None):
    """Use a pinned FCIDUMP when benchmarking or build fresh orbitals offline."""
    with lib.with_omp_threads(1) if lib.num_threads() > 1 else nullcontext():
        if path is not None:
            data = fcidump.read(str(path), verbose=False)
        else:
            from pyscf import gto, mcscf, scf

            mol = gto.M(
                atom=[("N", (0, 0, 0)), ("N", (0, 0, bond))],
                basis="6-31g",
                unit="Angstrom",
                verbose=0,
            )
            mf = scf.RHF(mol).run()
            if not mf.converged:
                raise ArithmeticError("RHF did not converge")
            space = mcscf.CASCI(mf, 16, 10)
            h, core = space.get_h1eff()
            data = dict(NORB=16, NELEC=10, H1=h, H2=space.get_h2eff(), ECORE=core)
        return dict(
            bond_angstrom=bond,
            orbitals="archive" if path else "fresh RHF",
            **calculate(data),
        )
