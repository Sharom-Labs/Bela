"""SymPy's ``sympy.functions.special.gamma_functions``: ``gamma``,
``loggamma``, ``polygamma``, ``digamma``, ``trigamma`` and the incomplete
gamma functions, built-in bela functions (evaluated in Rust)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core.function import DefinedFunction
from sympy_bela.core.singleton import S
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = [
    "digamma",
    "gamma",
    "loggamma",
    "lowergamma",
    "multigamma",
    "polygamma",
    "trigamma",
    "uppergamma",
]


class gamma(DefinedFunction):
    """The gamma function."""

    __slots__ = ()
    unbranched = True
    _singularities = (S.ComplexInfinity,)


class loggamma(DefinedFunction):
    """The log-gamma function."""

    __slots__ = ()

    def _eval_nseries(self, x, n, logx=None, cdir=0):
        # SymPy's signature: logx is optional here
        return DefinedFunction._eval_nseries(self, x, n, logx, cdir)


class polygamma(DefinedFunction):
    """The polygamma function ``polygamma(n, z)``."""

    __slots__ = ()


class digamma(_SpecialFunction):
    """The digamma function: ``digamma(z)`` is ``polygamma(0, z)``."""

    __slots__ = ()


class trigamma(_SpecialFunction):
    """The trigamma function: ``trigamma(z)`` is ``polygamma(1, z)``."""

    __slots__ = ()


class multigamma(_SpecialFunction):
    """The multivariate gamma function ``Gamma_p(x)``."""

    __slots__ = ()
    unbranched = True
    _index_args = (1,)


class lowergamma(_SpecialFunction):
    """The lower incomplete gamma function ``gamma(s, x)``."""

    __slots__ = ()


class uppergamma(_SpecialFunction):
    """The upper incomplete gamma function ``Gamma(s, x)``."""

    __slots__ = ()


_r._register_more(
    {
        c.__name__: c
        for c in (gamma, loggamma, polygamma, digamma, trigamma)
        + (multigamma, lowergamma, uppergamma)
    }
)


intlike = _r._native_function("intlike", __import__("sys").modules[__name__])
