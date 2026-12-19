"""SymPy's ``sympy.functions.special.polynomials``: the orthogonal
polynomials, built-in bela functions (evaluated, differentiated and
rewritten in Rust; the argument checks of ``fdiff`` are
``sympy_bela._sympy_bela.functions.special``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.special as _sp
from sympy_bela.core.function import DefinedFunction

__all__ = [
    "assoc_laguerre",
    "assoc_legendre",
    "chebyshevt",
    "chebyshevt_root",
    "chebyshevu",
    "chebyshevu_root",
    "gegenbauer",
    "hermite",
    "hermite_prob",
    "jacobi",
    "jacobi_normalized",
    "laguerre",
    "legendre",
]


class OrthogonalPolynomial(DefinedFunction):
    """Base class for the orthogonal polynomials."""

    __slots__ = ()

    #: The argument numbers whose ``fdiff`` raises ``ArgumentIndexError``.
    _index_args = (1,)

    def fdiff(self, argindex=1):
        return _sp.index_fdiff(self, argindex)


class jacobi(OrthogonalPolynomial):
    """The Jacobi polynomial ``P_n^{(a,b)}(x)``."""

    __slots__ = ()


class gegenbauer(OrthogonalPolynomial):
    """The Gegenbauer polynomial ``C_n^{(a)}(x)``."""

    __slots__ = ()


class chebyshevt(OrthogonalPolynomial):
    """The Chebyshev polynomial of the first kind ``T_n(x)``."""

    __slots__ = ()


class chebyshevu(OrthogonalPolynomial):
    """The Chebyshev polynomial of the second kind ``U_n(x)``."""

    __slots__ = ()


class chebyshevt_root(DefinedFunction):
    """The ``k``-th root of ``chebyshevt(n, x)``."""

    __slots__ = ()


class chebyshevu_root(DefinedFunction):
    """The ``k``-th root of ``chebyshevu(n, x)``."""

    __slots__ = ()


class legendre(OrthogonalPolynomial):
    """The Legendre polynomial ``P_n(x)``."""

    __slots__ = ()


class assoc_legendre(DefinedFunction):
    """The associated Legendre polynomial ``P_n^m(x)``."""

    __slots__ = ()
    _index_args = (1, 2)


class hermite(OrthogonalPolynomial):
    """The (physicists') Hermite polynomial ``H_n(x)``."""

    __slots__ = ()


class hermite_prob(OrthogonalPolynomial):
    """The probabilists' Hermite polynomial ``He_n(x)``."""

    __slots__ = ()


class laguerre(OrthogonalPolynomial):
    """The Laguerre polynomial ``L_n(x)``."""

    __slots__ = ()


class assoc_laguerre(OrthogonalPolynomial):
    """The generalized Laguerre polynomial ``L_n^{(alpha)}(x)``."""

    __slots__ = ()


_r._register_more(
    {
        c.__name__: c
        for c in (jacobi, gegenbauer, chebyshevt, chebyshevu)
        + (chebyshevt_root, chebyshevu_root, legendre, assoc_legendre)
        + (hermite, hermite_prob, laguerre, assoc_laguerre)
    }
)

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

jacobi_normalized = _f4._native_function("jacobi_normalized", _f4sys.modules[__name__])
del _f4, _f4sys
