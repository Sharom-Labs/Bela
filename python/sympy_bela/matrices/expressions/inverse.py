"""``Inverse``, the inverse of a square matrix
(``sympy.matrices.expressions.inverse``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import S
from sympy_bela.matrices.expressions.matexpr import _new
from sympy_bela.matrices.expressions.matpow import MatPow

__all__ = ["Inverse"]


class Inverse(MatPow):
    """``A**-1`` unevaluated: ``Inverse(A)``."""

    __slots__ = ()
    is_Inverse = True
    exp = S.NegativeOne

    def __new__(cls, mat, exp=S.NegativeOne):
        return _new(Inverse, mat, exp)

    @property
    def arg(self):
        return self.args[0]


_r._register_more({"Inverse": Inverse})
_r._native_install(Inverse, "Inverse")
refine_Inverse = _r._native_function("refine_Inverse", sys.modules[__name__])
