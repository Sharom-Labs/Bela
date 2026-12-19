"""``ElementwiseApplyFunction`` (``sympy.matrices.expressions.applyfunc``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["ElementwiseApplyFunction"]


class ElementwiseApplyFunction(MatrixExpr):
    """A function applied to each entry of a matrix: ``X.applyfunc(sin)``."""

    __slots__ = ()

    # `__new__` is a table operation (`ops::matrices::applyfunc`).

    @property
    def function(self):
        return self.args[0]

    @property
    def expr(self):
        return self.args[1]


_r._native_install(ElementwiseApplyFunction, "ElementwiseApplyFunction")
_r._register_more({"ElementwiseApplyFunction": ElementwiseApplyFunction})
