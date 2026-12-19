"""``Identity``, ``ZeroMatrix``, ``OneMatrix`` and the shapeless
``GenericIdentity`` and ``GenericZeroMatrix``
(``sympy.matrices.expressions.special``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.matrices.expressions.matexpr import MatrixExpr, _new

__all__ = [
    "GenericIdentity",
    "GenericZeroMatrix",
    "Identity",
    "MatrixUnit",
    "OneMatrix",
    "ZeroMatrix",
]


class ZeroMatrix(MatrixExpr):
    """The zero matrix of shape ``(m, n)``, the additive identity."""

    __slots__ = ()
    is_ZeroMatrix = True

    def __new__(cls, m, n):
        return _new(ZeroMatrix, m, n)


class GenericZeroMatrix(ZeroMatrix):
    """A zero matrix without a shape: ``MatAdd()``."""

    __slots__ = ()

    def __new__(cls):
        return _new(GenericZeroMatrix)


class Identity(MatrixExpr):
    """The ``n x n`` identity matrix."""

    __slots__ = ()
    is_Identity = True

    def __new__(cls, n):
        return _new(Identity, n)

    @property
    def is_square(self):
        return True


class GenericIdentity(Identity):
    """An identity matrix without a shape: ``MatMul()``."""

    __slots__ = ()

    def __new__(cls):
        return _new(GenericIdentity)


class OneMatrix(MatrixExpr):
    """The matrix of shape ``(m, n)`` whose entries are all one."""

    __slots__ = ()

    def __new__(cls, m, n, evaluate=False):
        return _new(OneMatrix, m, n, evaluate=evaluate)


class MatrixUnit(MatrixExpr):
    """A matrix with a single unit entry at row ``i``, column ``j``."""

    __slots__ = ()

    def __new__(cls, rows, cols, i, j):
        return _new(MatrixUnit, rows, cols, i, j)


_r._register_more(
    {
        c.__name__: c
        for c in (
            ZeroMatrix,
            GenericZeroMatrix,
            Identity,
            GenericIdentity,
            OneMatrix,
            MatrixUnit,
        )
    }
)
_r._native_install(OneMatrix, "OneMatrix")
