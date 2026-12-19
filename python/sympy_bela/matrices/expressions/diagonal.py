"""``DiagonalMatrix``, ``DiagonalOf`` and ``DiagMatrix``
(``sympy.matrices.expressions.diagonal``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import S
from sympy_bela.matrices.expressions.matexpr import MatrixExpr, _new

__all__ = ["DiagMatrix", "DiagonalMatrix", "DiagonalOf", "diagonalize_vector"]


class DiagonalMatrix(MatrixExpr):
    """The diagonal part of a matrix, as a matrix: ``DiagonalMatrix(A)``."""

    __slots__ = ()
    arg = property(lambda self: self.args[0])

    def __new__(cls, *args, **kwargs):
        return _new(DiagonalMatrix, *args, **kwargs)

    @property
    def diagonal_length(self):
        return _r._mat_method("diagonal_length", self)


class DiagonalOf(MatrixExpr):
    """The diagonal of a matrix, as a column vector: ``DiagonalOf(A)``."""

    __slots__ = ()
    arg = property(lambda self: self.args[0])

    def __new__(cls, *args, **kwargs):
        return _new(DiagonalOf, *args, **kwargs)

    @property
    def shape(self):
        return (_r._mat_method("diagonal_length", self), S.One)

    @property
    def diagonal_length(self):
        return self.shape[0]


class DiagMatrix(MatrixExpr):
    """The diagonal matrix of a vector: ``DiagMatrix(v)``."""

    __slots__ = ()

    def __new__(cls, vector):
        return _new(DiagMatrix, vector)

    @property
    def _vector(self):
        return self.args[0]


_r._register_more({c.__name__: c for c in (DiagonalMatrix, DiagonalOf, DiagMatrix)})
_r._native_install(DiagMatrix, "DiagMatrix")

diagonalize_vector = _r._native_function("diagonalize_vector", sys.modules[__name__])
