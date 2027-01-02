"""SymPy's ``sympy.functions.special.error_functions``: the error
functions and the exponential, logarithmic, trigonometric and Fresnel
integrals. They are built-in bela functions: ``eval``, ``fdiff``, the
assumptions, rewrites, series and ``evalf`` are in Rust
(``bela_special``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = [
    "E1",
    "Chi",
    "Ci",
    "Ei",
    "Li",
    "Shi",
    "Si",
    "erf",
    "erf2",
    "erf2inv",
    "erfc",
    "erfcinv",
    "erfi",
    "erfinv",
    "expint",
    "fresnelc",
    "fresnels",
    "li",
]


class erf(_SpecialFunction):
    """The Gauss error function."""

    __slots__ = ()
    unbranched = True


class erfc(_SpecialFunction):
    """The complementary error function, ``1 - erf(z)``."""

    __slots__ = ()
    unbranched = True


class erfi(_SpecialFunction):
    """The imaginary error function, ``-I*erf(I*z)``."""

    __slots__ = ()
    unbranched = True


class erf2(_SpecialFunction):
    """The two-argument error function, ``erf(y) - erf(x)``."""

    __slots__ = ()


class owens_t(_SpecialFunction):
    """Owen's T function of the normal distribution, which SymPy doesn't have.

    ``owens_t(h, a)`` is ``Integral(exp(-h**2*(1 + t**2)/2)/(1 + t**2), (t, 0, a))/(2*pi)``.
    For ``h >= 0`` and ``a > 0`` it is the probability that ``x > h`` and
    ``0 < y < a*x`` for two independent standard normal variables. It is even in
    ``h`` and odd in ``a``.

    As a function of a complex ``a`` it has the branch cuts of ``atan(a)``, on the
    imaginary axis from ``I`` to ``I*oo`` and from ``-I`` to ``-I*oo``. On a cut it is
    continuous from the same side as ``atan``: from the right for ``I*b`` and from
    the left for ``-I*b``, with ``b > 1``. In ``h`` it has no cuts.

    The name and the arguments are those of ``scipy.special.owens_t``.

    >>> from sympy_bela import owens_t
    >>> from sympy_bela.sympy import Symbol, oo
    >>> h, a = Symbol("h"), Symbol("a")
    >>> owens_t(0, a)
    atan(a)/(2*pi)
    >>> owens_t(h, -a)
    -owens_t(h, a)
    >>> owens_t(2, oo)
    erfc(sqrt(2))/4
    >>> owens_t(1, 2).evalf()
    0.0784681869930841
    """

    __slots__ = ()


class erfinv(_SpecialFunction):
    """The inverse error function."""

    __slots__ = ()


class erfcinv(_SpecialFunction):
    """The inverse complementary error function."""

    __slots__ = ()


class erf2inv(_SpecialFunction):
    """The inverse of ``erf2`` in its second argument."""

    __slots__ = ()


class Ei(_SpecialFunction):
    """The exponential integral."""

    __slots__ = ()


class expint(_SpecialFunction):
    """The generalized exponential integral ``E_nu(z)``."""

    __slots__ = ()


class li(_SpecialFunction):
    """The logarithmic integral."""

    __slots__ = ()


class Li(_SpecialFunction):
    """The offset logarithmic integral, ``li(z) - li(2)``."""

    __slots__ = ()


class TrigonometricIntegral(_SpecialFunction):
    """Base class of ``Si``, ``Ci``, ``Shi`` and ``Chi``."""

    __slots__ = ()


class Si(TrigonometricIntegral):
    """The sine integral."""

    __slots__ = ()


class Ci(TrigonometricIntegral):
    """The cosine integral."""

    __slots__ = ()


class Shi(TrigonometricIntegral):
    """The hyperbolic sine integral."""

    __slots__ = ()


class Chi(TrigonometricIntegral):
    """The hyperbolic cosine integral."""

    __slots__ = ()


class FresnelIntegral(_SpecialFunction):
    """Base class of the Fresnel integrals."""

    __slots__ = ()
    unbranched = True


class fresnels(FresnelIntegral):
    """The Fresnel integral ``S(z)``."""

    __slots__ = ()


class fresnelc(FresnelIntegral):
    """The Fresnel integral ``C(z)``."""

    __slots__ = ()


class _erfs(_SpecialFunction):
    """``exp(z**2)*erfc(z)``, a helper for the limits of the error
    functions."""

    __slots__ = ()


class _eis(_SpecialFunction):
    """``exp(-z)*Ei(z)``, a helper for the limits of ``Ei`` and ``li``."""

    __slots__ = ()


_r._register_more(
    {
        c.__name__: c
        for c in (
            erf,
            erfc,
            erfi,
            erf2,
            erfinv,
            erfcinv,
            erf2inv,
            owens_t,
            Ei,
            expint,
            li,
            Li,
            Si,
            Ci,
            Shi,
            Chi,
            fresnels,
            fresnelc,
            _erfs,
            _eis,
        )
    }
)

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4
from sympy_bela.core import I as I  # noqa: PLC0414 - live source binding
from sympy_bela.core import S as S  # noqa: PLC0414 - live source binding

E1 = _f4._native_function("E1", _f4sys.modules[__name__])
real_to_real_as_real_imag = _f4._native_function(
    "real_to_real_as_real_imag", _f4sys.modules[__name__]
)
del _f4, _f4sys
