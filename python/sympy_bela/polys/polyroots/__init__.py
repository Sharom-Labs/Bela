"""The root formulas of ``sympy.polys.polyroots`` (``roots_linear``, ...,
``preprocess_roots``, ``root_factors``); they run in Rust."""

import sympy_bela._sympy_bela as _r
from sympy_bela.polys import Poly, roots

__all__ = [
    "roots",
]


def roots_linear(f):
    """The root of a linear polynomial."""
    return _r._roots_named("linear", f._rep, False)


def roots_quadratic(f):
    """The roots of a quadratic polynomial."""
    return _r._roots_named("quadratic", f._rep, False)


def roots_cubic(f, trig=False):
    """The roots of a cubic polynomial (Cardano, or trigonometric)."""
    return _r._roots_named("cubic", f._rep, bool(trig))


def roots_quartic(f):
    """The roots of a quartic polynomial."""
    return _r._roots_named("quartic", f._rep, False)


def roots_binomial(f):
    """The roots of a binomial ``a*x**n + b``."""
    return _r._roots_named("binomial", f._rep, False)


def roots_quintic(f):
    """The roots of a solvable irreducible quintic (``[]`` if it isn't)."""
    return _r._roots_named("quintic", f._rep, False)


def roots_cyclotomic(f, factor=False):
    """The roots of a cyclotomic polynomial."""
    name = "cyclotomic_factor" if factor else "cyclotomic"
    return _r._roots_named(name, f._rep, False)


def preprocess_roots(poly):
    """``(coeff, poly)`` with the symbolic coefficients of ``poly``
    removed where possible."""
    coeff, rep = _r._preprocess_roots(poly._rep)
    return coeff, Poly._new(rep)


def root_factors(f, *gens, filter=None, **args):
    """The linear factors of a univariate polynomial from its roots, and
    the factor left over."""
    from sympy_bela.core import ordered

    F = Poly(f, *gens, **args)
    if F.is_multivariate:
        raise ValueError("multivariate polynomials are not supported")
    x = F.gens[0]
    zeros = roots(F, filter=filter)
    if not zeros:
        factors = [F]
    else:
        factors, n = [], 0
        for r, k in ordered(zeros.items()):
            factors, n = factors + [Poly(x - r, x)] * k, n + k
        if n < F.degree():
            g = factors[0]
            for p in factors[1:]:
                g = g * p
            factors.append(F.quo(g))
    if not isinstance(f, Poly):
        factors = [p.as_expr() for p in factors]
    return factors
