"""Schur numbers and sum-free partitions
(``sympy.combinatorics.schur_number``); the values and partitions are
computed in Rust (``bela_combinatorics::schur``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Function

__all__ = ["SchurNumber", "schur_partition"]


class SchurNumber(Function):
    """The Schur number ``S(k)``: the largest ``n`` for which ``1..n``
    splits into ``k`` sum-free sets (known for ``k <= 5``)."""


schur_partition = _r._native_function("schur_partition", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(SchurNumber, "SchurNumber")
