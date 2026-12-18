"""Exact sampling with probabilities proportional to min(2**n * p, 8)."""

from .examples import complete, paired
from .interference import compile_exact
from .local_program import Circuit, Parity, Wire, parse

__all__ = ["Circuit", "Wire", "Parity", "compile_exact", "paired", "complete", "parse"]
