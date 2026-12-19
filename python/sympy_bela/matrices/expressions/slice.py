"""``MatrixSlice`` (``sympy.matrices.expressions.slice``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Tuple
from sympy_bela.core.sympify import _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["MatrixSlice"]


def _index(i):
    """A Python index or slice as the tuple the native constructor takes:
    ``(i,)`` or ``(start, stop, step)``."""
    if isinstance(i, slice):
        i = (i.start, i.stop, i.step)
    if not isinstance(i, (tuple, list, Tuple)):
        return [_sympify(i)]
    return [None if v is None else _sympify(v) for v in i]


class MatrixSlice(MatrixExpr):
    """A slice of a matrix: ``A[1:3, :]``."""

    __slots__ = ()

    def __new__(cls, parent, rowslice, colslice):
        return _r._mat_slice(_sympify(parent), _index(rowslice), _index(colslice))

    parent = property(lambda self: self.args[0])
    rowslice = property(lambda self: self.args[1])
    colslice = property(lambda self: self.args[2])

    @property
    def on_diag(self):
        return self.rowslice == self.colslice


_r._register_more({"MatrixSlice": MatrixSlice})
slice_of_slice = _r._native_function("slice_of_slice", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
normalize = _r._native_function("normalize", sys.modules[__name__])
