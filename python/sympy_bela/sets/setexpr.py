"""SymPy's ``sympy.sets.setexpr``: ``SetExpr``, an expression taking the
values of a set, a shell over ``bela_sets::setexpr``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r

_sv1_eval_func = _r._native_function("slim_sv1_setexpr_eval_func")
from sympy_bela.core import Expr, SympifyError, sympify
from sympy_bela.lambda_function import Lambda

__all__ = ["SetExpr"]


def _operand(other):
    """``other`` sympified (``_sympifyit``), or None."""
    try:
        return sympify(other, strict=True)
    except SympifyError:
        return None


def _higher(self, other):
    """Whether ``other`` takes the operation (``call_highest_priority``)."""
    return getattr(other, "_op_priority", 0) > self._op_priority


def _binary(op, reflected_name):
    def method(self, other):
        other = _operand(other)
        if other is None:
            return NotImplemented
        if _higher(self, other) and hasattr(other, reflected_name):
            return getattr(other, reflected_name)(self)
        return _r._setexpr_op(op, self, other)

    return method


def _reflected(op, name):
    def method(self, other):
        other = _operand(other)
        if other is None:
            return NotImplemented
        if _higher(self, other) and hasattr(other, name):
            return getattr(other, name)(self)
        return _r._setexpr_op(op, other, self)

    return method


class SetExpr(Expr):
    """``SetExpr(set)``: an expression that can take on values of a set,
    with set arithmetic (``(SetExpr(Interval(0, 1)) + 1).set`` is
    ``Interval(1, 2)``)."""

    __slots__ = ()
    _op_priority = 11.0

    def __new__(cls, setarg):
        return _r._setexpr_new(setarg)

    set = property(lambda self: self.args[0])

    __add__ = _binary("add", "__radd__")
    __radd__ = _reflected("add", "__add__")
    __sub__ = _binary("sub", "__rsub__")
    __rsub__ = _reflected("sub", "__sub__")
    __mul__ = _binary("mul", "__rmul__")
    __rmul__ = _reflected("mul", "__mul__")
    __truediv__ = _binary("div", "__rtruediv__")
    __rtruediv__ = _reflected("div", "__truediv__")
    __pow__ = _binary("pow", "__rpow__")
    __rpow__ = _reflected("pow", "__pow__")

    def _eval_func(self, func):
        if not isinstance(func, Lambda):
            func = getattr(func, "__name__", func)
        return _sv1_eval_func(self, func)


_r._register_more({"SetExpr": SetExpr})
