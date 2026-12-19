"""``MatPow``, a power of a square matrix
(``sympy.matrices.expressions.matpow``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.matrices.expressions.matexpr import MatrixExpr, _new

__all__ = ["MatPow"]


class MatPow(MatrixExpr):
    """``A**n`` unevaluated: ``MatPow(A, n)``."""

    __slots__ = ()

    def __new__(cls, base, exp, evaluate=False, **options):
        return _new(MatPow, base, exp, evaluate=evaluate)

    @property
    def base(self):
        return self.args[0]

    @property
    def exp(self):
        return self.args[1]


_r._register_more({"MatPow": MatPow})
_r._native_install(MatPow, "MatPow")
