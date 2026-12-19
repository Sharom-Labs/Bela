"""SymPy's ``sympy.functions.special.zeta_functions``: ``zeta``,
``polylog``, ``lerchphi``, ``dirichlet_eta``, ``riemann_xi`` and
``stieltjes``, built-in bela functions (evaluated in Rust)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.special as _sp
from sympy_bela.core.function import DefinedFunction
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = ["dirichlet_eta", "lerchphi", "polylog", "riemann_xi", "stieltjes", "zeta"]


class zeta(DefinedFunction):
    """The Hurwitz zeta function ``zeta(s, a)``; ``zeta(s)`` is Riemann's."""

    __slots__ = ()

    def __new__(cls, s, a=None, **options):
        return _sp.optional_new(cls, s, a, **options)


class lerchphi(_SpecialFunction):
    """The Lerch transcendent ``Phi(z, s, a)``."""

    __slots__ = ()
    _index_args = (2,)


class polylog(_SpecialFunction):
    """The polylogarithm ``Li_s(z)``."""

    __slots__ = ()
    _index_args = (1,)


class dirichlet_eta(_SpecialFunction):
    """The Dirichlet eta function; ``dirichlet_eta(s, a)`` is its
    generalization."""

    __slots__ = ()

    def __new__(cls, s, a=None, **options):
        return _sp.optional_new(cls, s, a, **options)


class riemann_xi(_SpecialFunction):
    """The Riemann xi function."""

    __slots__ = ()


class stieltjes(_SpecialFunction):
    """The Stieltjes constants ``gamma_n`` (and ``gamma_n(a)``)."""

    __slots__ = ()

    def __new__(cls, n, a=None, **options):
        return _sp.optional_new(cls, n, a, **options)


_r._register_more(
    {
        c.__name__: c
        for c in (zeta, lerchphi, polylog, dirichlet_eta, riemann_xi, stieltjes)
    }
)
