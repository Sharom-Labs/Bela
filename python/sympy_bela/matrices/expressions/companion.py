"""``CompanionMatrix`` (``sympy.matrices.expressions.companion``); its
checks, shape and entries are in Rust
(``bela_matrices::expressions::companion``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core.sympify import _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["CompanionMatrix"]

_value = _r._native_function("_companion_matrix", sys.modules[__name__])


class CompanionMatrix(MatrixExpr):
    """The companion matrix of a monic univariate ``Poly``."""

    __slots__ = ()

    def __new__(cls, poly):
        return _value(_sympify(poly))


_r._register_more({"CompanionMatrix": CompanionMatrix})
_r._native_install(CompanionMatrix, "CompanionMatrix")
