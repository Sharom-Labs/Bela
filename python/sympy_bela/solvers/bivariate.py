"""SymPy's ``sympy.solvers.bivariate``: the Lambert-equation helpers of
``solve`` (in Rust)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify

__all__ = ["_filtered_gens", "_lambert", "_solve_lambert", "bivariate_type"]


def _filtered_gens(poly, symbol):
    """The generators of ``poly`` that contain ``symbol``, without one of
    each pair ``g``, ``1/g``."""
    return set(_r._filtered_gens(list(poly.gens), sympify(symbol)))


def _lambert(eq, x):
    """The Lambert solutions of ``a*log(b*X + c) + d*X + f = 0``."""
    return _r._lambert(sympify(eq), sympify(x))


def _solve_lambert(f, symbol, gens):
    """The solutions of the Lambert-type ``f``; NotImplementedError when
    it is not one."""
    return _r._solve_lambert(sympify(f), sympify(symbol), [sympify(g) for g in gens])


bivariate_type = _r._native_function("bivariate_type", _sys.modules[__name__])
