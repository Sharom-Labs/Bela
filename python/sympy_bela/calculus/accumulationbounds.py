"""``AccumulationBounds`` (``AccumBounds``): a real interval that is an
expression (``sympy.calculus.accumulationbounds``); the arithmetic,
comparisons and set operations are in Rust."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr, SympifyError, sympify
from sympy_bela.core.sympify import _sympify


def _operand(other):
    """``other`` sympified strictly, or ``None``."""
    try:
        other = sympify(other, strict=True)
    except SympifyError:
        return None
    return other if isinstance(other, Expr) else None


def _binop(op, a, b):
    if b is None:
        return NotImplemented
    return _r._accum_binop(op, a, b)


class AccumulationBounds(Expr):
    """The interval ``[min, max]`` of the values an expression takes,
    with interval arithmetic: ``AccumBounds(1, 2) + 1`` is
    ``AccumBounds(2, 3)`` and ``sin(oo)`` is ``AccumBounds(-1, 1)``."""

    __slots__ = ()
    is_extended_real = True

    _op_priority = 11.0

    def __new__(cls, min, max):
        return _r._accum_new(_sympify(min), _sympify(max))

    @property
    def min(self):
        """The lower bound."""
        return self.args[0]

    @property
    def max(self):
        """The upper bound."""
        return self.args[1]

    @property
    def delta(self):
        """The width ``max - min``."""
        return self.max - self.min

    @property
    def mid(self):
        """The midpoint ``(min + max)/2``."""
        return (self.min + self.max) / 2

    def _eval_power(self, other):
        return self.__pow__(other)

    def __add__(self, other):
        return _binop("add", self, _operand(other))

    __radd__ = __add__

    def __sub__(self, other):
        return _binop("sub", self, _operand(other))

    def __rsub__(self, other):
        o = _operand(other)
        return NotImplemented if o is None else _r._accum_binop("sub", o, self)

    def __mul__(self, other):
        return _binop("mul", self, _operand(other))

    __rmul__ = __mul__

    def __truediv__(self, other):
        return _binop("truediv", self, _operand(other))

    def __rtruediv__(self, other):
        o = _operand(other)
        return NotImplemented if o is None else _r._accum_binop("truediv", o, self)

    def __pow__(self, other, mod=None):
        if mod is not None:
            return NotImplemented
        return _binop("pow", self, _operand(other))

    def __rpow__(self, other, mod=None):
        o = _operand(other)
        if mod is not None or o is None:
            return NotImplemented
        return _r._accum_binop("pow", o, self)

    def __neg__(self):
        return _r._accum_neg(self)

    def __abs__(self):
        return _r._accum_abs(self)

    def __contains__(self, other):
        return _r._accum_contains(self, _sympify(other))


#: ``AccumulationBounds``, by its short name.
AccumBounds = AccumulationBounds

_r._register_more({"AccumulationBounds": AccumulationBounds})

__all__ = ["AccumBounds", "AccumulationBounds"]

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(AccumulationBounds, "AccumulationBounds")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(AccumulationBounds, "AccumulationBounds")

import sys as _r4sys

_accum_bounds = _r4n._native_function("_accum_bounds", _r4sys.modules[__name__])
