"""SymPy's ``sympy.functions.elementary.complexes``: ``re``, ``im``,
``sign``, ``Abs``, ``arg``, ``conjugate``, ``transpose``, ``adjoint`` and
the polar helpers, built-in bela functions (evaluated in Rust; the
methods are ``sympy_bela._sympy_bela.functions.elementary``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.elementary as _el
from sympy_bela.core.function import DefinedFunction

__all__ = [
    "Abs",
    "adjoint",
    "arg",
    "conjugate",
    "im",
    "periodic_argument",
    "polar_lift",
    "polarify",
    "principal_branch",
    "re",
    "sign",
    "transpose",
    "unbranched_argument",
    "unpolarify",
]


class re(DefinedFunction):
    """The real part."""

    __slots__ = ()
    unbranched = True
    _singularities = True
    is_extended_real = True


class im(DefinedFunction):
    """The imaginary part."""

    __slots__ = ()
    unbranched = True
    _singularities = True
    is_extended_real = True


class sign(DefinedFunction):
    """The complex sign: ``z/Abs(z)``, or 0."""

    __slots__ = ()
    _singularities = True
    is_complex = True


class Abs(DefinedFunction):
    """The absolute value."""

    __slots__ = ()
    unbranched = True
    _singularities = True
    is_extended_negative = False
    is_extended_nonnegative = True
    is_extended_real = True


class arg(DefinedFunction):
    """The argument (angle) of a complex number."""

    __slots__ = ()
    _singularities = True
    is_extended_real = True
    is_finite = True
    is_real = True


class conjugate(DefinedFunction):
    """The complex conjugate."""

    __slots__ = ()
    _singularities = True


class transpose(DefinedFunction):
    """Linear map transposition (of a matrix argument, its transpose)."""

    __slots__ = ()
    __new__ = _el.matrix_aware_new
    _matrix_method = "transpose"


class adjoint(DefinedFunction):
    """Conjugate transpose or Hermite conjugation (of a matrix argument,
    its adjoint)."""

    __slots__ = ()
    __new__ = _el.matrix_aware_new
    _matrix_method = "adjoint"


class polar_lift(DefinedFunction):
    """Lift an argument to the Riemann surface of the logarithm."""

    __slots__ = ()
    is_polar = True
    is_comparable = False


class periodic_argument(DefinedFunction):
    """The argument of a polar number, modulo ``period``."""

    __slots__ = ()


class principal_branch(DefinedFunction):
    """The principal branch of a polar number, modulo ``period``."""

    __slots__ = ()
    is_polar = True
    is_comparable = False


_r._register_more(
    {
        c.__name__: c
        for c in (re, im, sign, Abs, arg, conjugate, transpose, adjoint)
        + (polar_lift, periodic_argument, principal_branch)
    }
)

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

polarify = _f4._native_function("polarify", _f4sys.modules[__name__])
unbranched_argument = _f4._native_function(
    "unbranched_argument", _f4sys.modules[__name__]
)
unpolarify = _f4._native_function("unpolarify", _f4sys.modules[__name__])
del _f4, _f4sys

from sympy_bela import _sympy_bela as _m4

_m4._native_install(sign, "sign")
del _m4
