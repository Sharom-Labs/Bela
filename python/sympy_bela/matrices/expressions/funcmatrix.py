"""``FunctionMatrix``, a matrix of entries ``f(i, j)``
(``sympy.matrices.expressions.funcmatrix``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Dummy, FunctionClass, sympify
from sympy_bela.core.sympify import _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["FunctionMatrix"]


class FunctionMatrix(MatrixExpr):
    """``FunctionMatrix(rows, cols, lamda)``: the entry ``(i, j)`` is
    ``lamda(i, j)``."""

    __slots__ = ()

    def __new__(cls, rows, cols, lamda):
        from sympy_bela.lambda_function import Lambda

        rows, cols = _sympify(rows), _sympify(cols)
        lamda = sympify(lamda)
        if not isinstance(lamda, (FunctionClass, Lambda)):
            raise ValueError(  # noqa: TRY004 (SymPy's)
                f"{lamda} should be compatible with SymPy function classes."
            )
        if not isinstance(lamda, Lambda):
            i, j = Dummy("i"), Dummy("j")
            lamda = Lambda((i, j), lamda(i, j))
        return _r._mat_new("FunctionMatrix", [rows, cols, lamda])

    @property
    def lamda(self):
        return self.args[2]


_r._register_more({"FunctionMatrix": FunctionMatrix})
