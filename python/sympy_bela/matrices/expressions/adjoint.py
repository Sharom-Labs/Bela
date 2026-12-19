"""``Adjoint``, the conjugate transpose (``sympy.matrices.expressions.adjoint``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.matrices.expressions.matexpr import MatrixExpr, _new

__all__ = ["Adjoint"]


class Adjoint(MatrixExpr):
    """The Hermitian adjoint of a matrix, unevaluated: ``Adjoint(A)``;
    ``adjoint(A)`` evaluates it."""

    __slots__ = ()
    is_Adjoint = True

    def __new__(cls, *args, **kwargs):
        return _new(Adjoint, *args, **kwargs)

    @property
    def arg(self):
        return self.args[0]


_r._register_more({"Adjoint": Adjoint})
_r._native_install(Adjoint, "Adjoint")
