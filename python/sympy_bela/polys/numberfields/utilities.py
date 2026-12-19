"""SymPy's ``sympy.polys.numberfields.utilities`` (Rust:
``sympy_bela._sympy_bela.polys.numberfields.utilities``)."""

from sympy_bela._sympy_bela.polys.numberfields.utilities import (
    _CoeffSearch,
    extract_fundamental_discriminant,
    is_int,  # noqa: F401
    isolate,
    supplement_a_subspace,  # noqa: F401
)

__all__ = [
    "AlgIntPowers",
    "coeff_search",
    "extract_fundamental_discriminant",
    "isolate",
]


def coeff_search(m, R):
    """Generate coefficients for searching through polynomials: lists of
    length ``m``, starting from ``[R] * m``."""
    return _CoeffSearch(m, R)


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r

is_rat = _r._native_function("is_rat", _sys.modules[__name__])
get_num_denom = _r._native_function("get_num_denom", _sys.modules[__name__])


class AlgIntPowers:
    r"""
    Compute the powers of an algebraic integer.

    Explanation
    ===========

    Given an algebraic integer $\theta$ by its monic irreducible polynomial
    ``T`` over :ref:`ZZ`, this class computes representations of arbitrarily
    high powers of $\theta$, as :ref:`ZZ`-linear combinations over
    $\{1, \theta, \ldots, \theta^{n-1}\}$, where $n = \deg(T)$.

    The representations are computed using the linear recurrence relations for
    powers of $\theta$, derived from the polynomial ``T``. See [1], Sec. 4.2.2.

    Optionally, the representations may be reduced with respect to a modulus.

    Examples
    ========

    >>> from sympy import Poly, cyclotomic_poly
    >>> from sympy.polys.numberfields.utilities import AlgIntPowers
    >>> T = Poly(cyclotomic_poly(5))
    >>> zeta_pow = AlgIntPowers(T)
    >>> print(zeta_pow[0])
    [1, 0, 0, 0]
    >>> print(zeta_pow[1])
    [0, 1, 0, 0]
    >>> print(zeta_pow[4])  # doctest: +SKIP
    [-1, -1, -1, -1]
    >>> print(zeta_pow[24])  # doctest: +SKIP
    [-1, -1, -1, -1]

    References
    ==========

    .. [1] Cohen, H. *A Course in Computational Algebraic Number Theory.*

    """


_r._native_install(AlgIntPowers, "AlgIntPowers")

from sympy_bela.polys.domains import QQ, ZZ  # noqa: F401 - live source bindings
