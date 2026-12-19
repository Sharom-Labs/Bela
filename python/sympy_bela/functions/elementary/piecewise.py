"""SymPy's ``sympy.functions.elementary.piecewise``: ``Piecewise``, its
``ExprCondPair`` arguments, ``piecewise_fold`` and
``piecewise_exclusive`` (evaluated in Rust; the constructors are
``sympy_bela._sympy_bela.functions.elementary``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.elementary as _el
from sympy_bela.core.containers import Tuple
from sympy_bela.core.function import DefinedFunction
from sympy_bela.core.singleton import S

Undefined = S.NaN

__all__ = ["ExprCondPair", "Piecewise", "piecewise_exclusive", "piecewise_fold"]


class ExprCondPair(Tuple):
    """An ``(expr, cond)`` pair of a ``Piecewise``."""

    __slots__ = ()
    __new__ = _el.expr_cond_pair_new

    @property
    def expr(self):
        return self.args[0]

    @property
    def cond(self):
        return self.args[1]

    @property
    def is_commutative(self):
        return self.expr.is_commutative


class Piecewise(DefinedFunction):
    """``Piecewise((expr, cond), ...)``: the first expression whose
    condition holds."""

    __slots__ = ()
    nargs = None
    is_Piecewise = True
    __new__ = _el.piecewise_new

    def _eval_interval(self, sym, a, b, _first=True):
        return _el.piecewise_eval_interval(self, sym, a, b)

    def _intervals(self, sym, err_on_Eq=False):
        """``(True, [(a, b, expr, i), ...])``: the intervals in which each
        expression applies, or ``(False, message)``."""
        return _el.piecewise_intervals(self, sym, err_on_Eq)


_r._register_more({"ExprCondPair": ExprCondPair, "Piecewise": Piecewise})

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

piecewise_exclusive = _f4._native_function(
    "piecewise_exclusive", _f4sys.modules[__name__]
)
piecewise_fold = _f4._native_function("piecewise_fold", _f4sys.modules[__name__])
del _f4, _f4sys

from sympy_bela import _sympy_bela as _m4

_m4._native_install(Piecewise, "Piecewise")
del _m4

from sympy_bela import _sympy_bela as _m4

_m4._native_install(Piecewise, "Piecewise")
del _m4

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(Piecewise, "Piecewise")
