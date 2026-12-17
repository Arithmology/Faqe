"""Consume one complete caller-owned array. There is no state between jobs."""

import ctypes as ct
from functools import lru_cache

import numpy as np

from .native import executable

ROW = np.dtype([("word", "<u8"), ("position", "<u8")])
CALLBACK = ct.CFUNCTYPE(ct.c_double, ct.c_uint32, ct.c_uint64)


@lru_cache(maxsize=1)
def _load():
    native = ct.CDLL(str(executable("batch")))
    native.fold.restype = ct.c_int64
    native.fold.argtypes = [ct.c_void_p, ct.c_size_t, CALLBACK]
    return native


def requests(words):
    rows = np.empty(len(words), dtype=ROW)
    rows["word"] = words
    return rows


def consume(rows, callback=None):
    if (
        rows.dtype != ROW
        or rows.ndim != 1
        or not rows.flags.c_contiguous
        or not rows.flags.writeable
        or rows.ctypes.data % 8
    ):
        raise ValueError("Provide aligned, writable request rows")
    errors = []

    def invoke(w, index):
        try:
            return float(callback(w, index))
        except BaseException as ex:
            errors.append(ex)
            return float("nan")

    f = CALLBACK(invoke) if callback is not None else CALLBACK()
    count = _load().fold(rows.ctypes.data, len(rows), f)
    if errors:
        raise errors[0]
    if count < 0:
        raise ValueError("Invalid input word or score")
    return rows["word"].view("<f8"), count
