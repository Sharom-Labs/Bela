"""``Determinant``, ``det``, ``Permanent`` and ``per``
(``sympy.matrices.expressions.determinant``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr, sympify

__all__ = ["Determinant", "Permanent", "det", "per"]


class Determinant(Expr):
    """The determinant of a matrix, unevaluated: ``Determinant(A)``."""

    __slots__ = ()
    is_commutative = True

    def __new__(cls, mat):
        return _r._mat_new("Determinant", [sympify(mat)])

    @property
    def arg(self):
        return self.args[0]

    @property
    def kind(self):
        return self.arg.kind.element_kind


det = _r._native_function("det", sys.modules[__name__])


class Permanent(Expr):
    """The permanent of a matrix, unevaluated: ``Permanent(A)``."""

    __slots__ = ()

    def __new__(cls, mat):
        return _r._mat_new("Permanent", [sympify(mat)])

    @property
    def arg(self):
        return self.args[0]


_r._register_more({c.__name__: c for c in (Determinant, Permanent)})
_r._native_install(Determinant, "Determinant")
_r._native_install(Permanent, "Permanent")

per = _r._native_function("per", sys.modules[__name__])
refine_Determinant = _r._native_function("refine_Determinant", sys.modules[__name__])
