"""SymPy's ``sympy.functions.special.beta_functions``: ``beta`` and the
incomplete beta functions, built-in bela functions (evaluated in
Rust)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.special as _sp
from sympy_bela.core.function import DefinedFunction
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = ["beta", "betainc", "betainc_regularized"]


class beta(DefinedFunction):
    """The Euler beta function ``beta(x, y)``; ``beta(x)`` is ``beta(x, x)``."""

    __slots__ = ()
    unbranched = True

    def __new__(cls, x, y=None, **options):
        return _sp.optional_new(cls, x, y, **options)


class betainc(_SpecialFunction):
    """The generalized incomplete beta function ``B_(x1, x2)(a, b)``."""

    __slots__ = ()
    unbranched = True
    _index_args = (1, 2)


class betainc_regularized(_SpecialFunction):
    """The regularized incomplete beta function ``I_(x1, x2)(a, b)``."""

    __slots__ = ()
    unbranched = True
    _index_args = (1, 2)

    def __new__(cls, a, b, x1, x2, **options):
        return _SpecialFunction.__new__(cls, a, b, x1, x2, **options)


_r._register_more(
    {"beta": beta, "betainc": betainc, "betainc_regularized": betainc_regularized}
)

from sympy_bela import _sympy_bela as _m4

_m4._native_install(beta, "beta")
del _m4
