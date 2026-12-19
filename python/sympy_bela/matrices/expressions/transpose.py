"""``Transpose`` and ``transpose`` (``sympy.matrices.expressions.transpose``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.matrices.expressions.matexpr import MatrixExpr, _new

__all__ = ["Transpose", "transpose"]


class Transpose(MatrixExpr):
    """The transpose of a matrix, unevaluated: ``Transpose(A)``; ``A.T``
    evaluates it."""

    __slots__ = ()
    is_Transpose = True

    def __new__(cls, *args, **kwargs):
        return _new(Transpose, *args, **kwargs)

    @property
    def arg(self):
        return self.args[0]


transpose = _r._native_function("transpose", sys.modules[__name__])


_r._register_more({"Transpose": Transpose})
_r._native_install(Transpose, "Transpose")
refine_Transpose = _r._native_function("refine_Transpose", sys.modules[__name__])
