"""SymPy's ``sympy.functions.elementary.trigonometric``: the trigonometric
functions and their inverses, built-in bela functions (``eval``, the
derivatives, assumptions, rewrites, series and ``evalf`` are in Rust)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.elementary as _el
from sympy_bela.core.function import DefinedFunction, _rewrite_methods
from sympy_bela.core.singleton import S

__all__ = [
    "InverseTrigonometricFunction",
    "ReciprocalTrigonometricFunction",
    "TrigonometricFunction",
    "acos",
    "acot",
    "acsc",
    "asec",
    "asin",
    "atan",
    "atan2",
    "cos",
    "cot",
    "csc",
    "sec",
    "sin",
    "sinc",
    "tan",
]


class TrigonometricFunction(DefinedFunction):
    """Base class for the trigonometric functions."""

    __slots__ = ()
    unbranched = True
    _singularities = (S.ComplexInfinity,)

    def period(self, symbol=None):
        return _el.trig_period(self, symbol)


class sin(TrigonometricFunction):
    """The sine function."""

    __slots__ = ()


class cos(TrigonometricFunction):
    """The cosine function."""

    __slots__ = ()


class tan(TrigonometricFunction):
    """The tangent function."""

    __slots__ = ()


class cot(TrigonometricFunction):
    """The cotangent function."""

    __slots__ = ()


class ReciprocalTrigonometricFunction(TrigonometricFunction):
    """Base class for the reciprocal trigonometric functions, ``sec`` and
    ``csc``."""

    __slots__ = ()
    _singularities = (S.ComplexInfinity,)


class sec(ReciprocalTrigonometricFunction):
    """The secant: ``1/cos(x)``."""

    __slots__ = ()


class csc(ReciprocalTrigonometricFunction):
    """The cosecant: ``1/sin(x)``."""

    __slots__ = ()


class sinc(DefinedFunction):
    """The unnormalized sinc function, ``sin(x)/x``."""

    __slots__ = ()
    _singularities = (S.ComplexInfinity,)
    unbranched = True


class InverseTrigonometricFunction(DefinedFunction):
    """Base class for the inverse trigonometric functions."""

    __slots__ = ()
    _singularities = (S.One, S.NegativeOne, S.Zero, S.ComplexInfinity)


class asin(InverseTrigonometricFunction):
    """The inverse sine."""

    __slots__ = ()


class acos(InverseTrigonometricFunction):
    """The inverse cosine."""

    __slots__ = ()


class atan(InverseTrigonometricFunction):
    """The inverse tangent."""

    __slots__ = ()
    _singularities = (S.ImaginaryUnit, -S.ImaginaryUnit)


class acot(InverseTrigonometricFunction):
    """The inverse cotangent."""

    __slots__ = ()
    _singularities = (S.ImaginaryUnit, -S.ImaginaryUnit)


class asec(InverseTrigonometricFunction):
    """The inverse secant."""

    __slots__ = ()


class acsc(InverseTrigonometricFunction):
    """The inverse cosecant."""

    __slots__ = ()


class atan2(InverseTrigonometricFunction):
    """``atan2(y, x)``: the angle of ``x + I*y``."""

    __slots__ = ()


_r._register_more(
    {
        c.__name__: c
        for c in (sin, cos, tan, cot, sec, csc, sinc)
        + (asin, acos, atan, acot, asec, acsc, atan2)
    }
)

_rewrite_methods(
    {
        sin: "Pow besselj cos cot csc exp pow sec sinc sincos sqrt tan",
        cos: "Pow besselj cot csc exp pow sec sin sincos sqrt tan",
        tan: "Pow besselj cos cot csc exp pow sec sin sincos sqrt",
        cot: "Pow besselj cos csc exp pow sec sin sincos sqrt tan",
        sec: "Pow besselj cos cot csc exp pow sin sincos sqrt tan",
        csc: "Pow besselj cos cot exp pow sec sin sincos sqrt tan",
        sinc: "jn sin",
        asin: "acos acot acsc asec atan log tractable",
        acos: "acot acsc asec asin atan log tractable",
        atan: "acos acot acsc asec asin log tractable",
        acot: "acos acsc asec asin atan log tractable",
        asec: "acos acot acsc asin atan log tractable",
        acsc: "acos acot asec asin atan log tractable",
        atan2: "arg atan log",
    }
)

from sympy_bela import _sympy_bela as _m4

_m4._native_install(ReciprocalTrigonometricFunction, "ReciprocalTrigonometricFunction")
del _m4
