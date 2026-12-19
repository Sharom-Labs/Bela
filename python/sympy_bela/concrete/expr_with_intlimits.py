"""SymPy's ``sympy.concrete.expr_with_intlimits``: ``ExprWithIntLimits``,
whose variables take integer values, and ``ReorderError``. The limit
manipulations are Rust (``sympy_bela._sympy_bela.concrete``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.concrete.expr_with_limits import ExprWithLimits

__all__ = ["ExprWithIntLimits", "ReorderError"]


class ReorderError(NotImplementedError):
    """Raised when two limits of a Sum or Product can't be interchanged."""

    def __init__(self, expr, msg):
        super().__init__(f"{expr} could not be reordered: {msg}.")


class ExprWithIntLimits(ExprWithLimits):
    """``ExprWithLimits`` whose variables take integer values."""

    __slots__ = ()

    @property
    def has_empty_sequence(self):
        return _r._limits_property(self, "has_empty_sequence")


_r._native_install(ExprWithIntLimits, "ExprWithIntLimits")
