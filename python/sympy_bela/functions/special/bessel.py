"""SymPy's ``sympy.functions.special.bessel``: the Bessel, Hankel, spherical
Bessel and Airy functions and ``marcumq``. They are built-in bela
functions: ``eval``, ``fdiff``, the assumptions, rewrites, series and
``evalf`` are in Rust (``bela_special::bessel``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = [
    "airyai",
    "airyaiprime",
    "airybi",
    "airybiprime",
    "besseli",
    "besselj",
    "besselk",
    "bessely",
    "hankel1",
    "hankel2",
    "hn1",
    "hn2",
    "jn",
    "jn_zeros",
    "marcumq",
    "yn",
]


class BesselBase(_SpecialFunction):
    """The base class of the Bessel-type functions ``f(nu, z)``."""

    __slots__ = ()
    _index_args = (1,)

    @property
    def order(self):
        return self.args[0]

    @property
    def argument(self):
        return self.args[1]


class besselj(BesselBase):
    """The Bessel function of the first kind ``J_nu(z)``."""

    __slots__ = ()


class bessely(BesselBase):
    """The Bessel function of the second kind ``Y_nu(z)``."""

    __slots__ = ()


class besseli(BesselBase):
    """The modified Bessel function of the first kind ``I_nu(z)``."""

    __slots__ = ()


class besselk(BesselBase):
    """The modified Bessel function of the second kind ``K_nu(z)``."""

    __slots__ = ()


class hankel1(BesselBase):
    """The Hankel function of the first kind ``J_nu(z) + I*Y_nu(z)``."""

    __slots__ = ()


class hankel2(BesselBase):
    """The Hankel function of the second kind ``J_nu(z) - I*Y_nu(z)``."""

    __slots__ = ()


class SphericalBesselBase(BesselBase):
    """The base class of the spherical Bessel functions."""

    __slots__ = ()


class SphericalHankelBase(SphericalBesselBase):
    """The base class of the spherical Hankel functions."""

    __slots__ = ()


class jn(SphericalBesselBase):
    """The spherical Bessel function of the first kind ``j_nu(z)``."""

    __slots__ = ()


class yn(SphericalBesselBase):
    """The spherical Bessel function of the second kind ``y_nu(z)``."""

    __slots__ = ()


class hn1(SphericalHankelBase):
    """The spherical Hankel function of the first kind."""

    __slots__ = ()
    _hankel_kind_sign = 1


class hn2(SphericalHankelBase):
    """The spherical Hankel function of the second kind."""

    __slots__ = ()
    _hankel_kind_sign = -1


class AiryBase(_SpecialFunction):
    """The base class of the Airy functions."""

    __slots__ = ()


class airyai(AiryBase):
    """The Airy function ``Ai(z)``."""

    __slots__ = ()
    nargs = 1
    unbranched = True


class airybi(AiryBase):
    """The Airy function ``Bi(z)``."""

    __slots__ = ()
    nargs = 1
    unbranched = True


class airyaiprime(AiryBase):
    """The derivative ``Ai'(z)`` of the Airy function ``Ai``."""

    __slots__ = ()
    nargs = 1
    unbranched = True


class airybiprime(AiryBase):
    """The derivative ``Bi'(z)`` of the Airy function ``Bi``."""

    __slots__ = ()
    nargs = 1
    unbranched = True


class marcumq(_SpecialFunction):
    """The generalized Marcum Q-function ``Q_m(a, b)``."""

    __slots__ = ()
    _index_args = (1,)

    def _eval_rewrite_as_Integral(self, m, a, b, **kwargs):
        x = kwargs.get("x")
        return _r.marcumq_rewrite(m, a, b, False, None if x is None else sympify(x))

    def _eval_rewrite_as_Sum(self, m, a, b, **kwargs):
        k = kwargs.get("k")
        return _r.marcumq_rewrite(m, a, b, True, None if k is None else sympify(k))


class _besseli(_SpecialFunction):
    """``exp(-z)*besseli(nu, z)``, for the limits at infinity."""

    __slots__ = ()


class _besselk(_SpecialFunction):
    """``exp(z)*besselk(nu, z)``, for the limits at infinity."""

    __slots__ = ()


_r._register_more(
    {
        "besselj": besselj,
        "bessely": bessely,
        "besseli": besseli,
        "besselk": besselk,
        "hankel1": hankel1,
        "hankel2": hankel2,
        "jn": jn,
        "yn": yn,
        "hn1": hn1,
        "hn2": hn2,
        "airyai": airyai,
        "airybi": airybi,
        "airyaiprime": airyaiprime,
        "airybiprime": airybiprime,
        "marcumq": marcumq,
        "_besseli": _besseli,
        "_besselk": _besselk,
    }
)

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

jn_zeros = _f4._native_function("jn_zeros", _f4sys.modules[__name__])
del _f4, _f4sys
