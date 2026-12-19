"""``Trace`` and ``trace`` (``sympy.matrices.expressions.trace``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr, sympify
from sympy_bela.kind import UndefinedKind

__all__ = ["Trace", "trace"]


class Trace(Expr):
    """The trace of a matrix, unevaluated: ``Trace(A)``."""

    __slots__ = ()
    is_commutative = True
    is_Trace = True
    kind = UndefinedKind

    def __new__(cls, mat):
        return _r._mat_new("Trace", [sympify(mat)])

    @property
    def arg(self):
        return self.args[0]

    def _eval_rewrite_as_Sum(self, expr, **kwargs):
        return _r._mat_method("trace_rewrite_sum", self)

    def _normalize(self):
        return _r._mat_method("trace_normalize", self)


trace = _r._native_function("trace", sys.modules[__name__])


_r._register_more({"Trace": Trace})
_r._native_install(Trace, "Trace")
