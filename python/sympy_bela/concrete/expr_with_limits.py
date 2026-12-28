"""SymPy's ``sympy.concrete.expr_with_limits``: ``ExprWithLimits`` and
``AddWithLimits``, the bases of ``Sum``, ``Product`` and ``Integral``.
Construction from the limits is Rust (``sympy_bela._sympy_bela.concrete``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.concrete as _c
from sympy_bela.core.expr import Expr
from sympy_bela.core.function import _parent_derivative

__all__ = ["AddWithLimits", "ExprWithLimits"]

_process_limits = _c._process_limits


class ExprWithLimits(Expr):
    """Base class of ``Sum`` and ``Product``: ``function`` with ``limits``
    ``(variable, lower, upper)``."""

    __slots__ = ()
    __new__ = _c.limits_new

    @property
    def function(self):
        return self.args[0]

    @property
    def kind(self):
        return self.function.kind

    @property
    def limits(self):
        return self.args[1:]

    @property
    def variables(self):
        return [l[0] for l in self.limits]

    @property
    def bound_symbols(self):
        return [l[0] for l in self.limits if len(l) != 1]

    @property
    def is_number(self):
        return not self.free_symbols

    @property
    def has_finite_limits(self):
        return _r._limits_property(self, "has_finite_limits")

    @property
    def has_reversed_limits(self):
        return _r._limits_property(self, "has_reversed_limits")

    def _eval_interval(self, x, a, b):
        return _c.eval_interval(self, x, a, b)

    _eval_derivative = _parent_derivative


class AddWithLimits(ExprWithLimits):
    """Base class of ``Sum`` and ``Integral``."""

    __slots__ = ()
