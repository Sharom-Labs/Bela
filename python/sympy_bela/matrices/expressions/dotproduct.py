"""``DotProduct`` of two vectors (``sympy.matrices.expressions.dotproduct``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr
from sympy_bela.core.sympify import _sympify

__all__ = ["DotProduct"]


class DotProduct(Expr):
    """The dot product of two vectors, unevaluated: ``DotProduct(a, b)``."""

    __slots__ = ()

    def __new__(cls, arg1, arg2):
        return _r._mat_new("DotProduct", [_sympify(arg1), _sympify(arg2)])


_r._register_more({"DotProduct": DotProduct})
_r._native_install(DotProduct, "DotProduct")
