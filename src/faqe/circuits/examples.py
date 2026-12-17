from .local_program import Circuit, Parity, Wire


def complete(n):
    ops = [Wire(i, 1, 1) for i in range(n)]
    ops.extend(Parity(i, j, 1 + 1j) for i in range(n) for j in range(i))
    ops.extend(Wire(i, 1, 1) for i in range(n))
    return Circuit(n, tuple(ops), tuple(range(n)), len(ops))


def paired(n, linked=False):
    assert n > 0 and n % 2 == 0
    ops = [Wire(i, 1, 1j) for i in range(n)]
    ops.extend(Parity(i, n - 1 - i, 2 + 1j) for i in range(n // 2))
    if linked:
        assert n >= 4
        ops.extend(Wire(i, 1, 0) for i in range(n))
        ops.extend(
            Parity(i, n - 1 - ((i + 1) % (n // 2)), 6 + 7j) for i in range(n // 2)
        )
    ops.extend(Wire(i, 32, 1) if i < n // 2 else Wire(i, 1, 0) for i in range(n))
    return Circuit(n, tuple(ops), tuple(range(n)), len(ops))
