"""Tools for solving inequalities and systems of inequalities, as
``sympy.solvers.inequalities``; the work is done in Rust
(``bela_sets::inequalities``)."""

import sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core import (
    S,  # noqa: F401 - retained public re-export
    sympify,
)
from sympy_bela.polys import Poly  # noqa: F401 - retained public re-export

__all__ = [
    "reduce_abs_inequalities",
    "reduce_abs_inequality",
    "reduce_inequalities",
    "reduce_rational_inequalities",
    "solve_poly_inequalities",
    "solve_poly_inequality",
    "solve_rational_inequalities",
    "solve_univariate_inequality",
]


_sv1_pt = _r._native_function("slim_sv1_ineq_pt")
_sv1_solve_inequality = _r._native_function("_solve_inequality")


def _pt(start, end):
    """Return a point between start and end."""
    return _sv1_pt(sympify(start), sympify(end))


def _solve_inequality(ie, s, linear=False):
    """Return the inequality with s isolated on the left, if possible."""
    return _sv1_solve_inequality(sympify(ie), sympify(s), bool(linear))


solve_poly_inequality = _r._native_function(
    "solve_poly_inequality", sys.modules[__name__]
)
solve_poly_inequalities = _r._native_function(
    "solve_poly_inequalities", sys.modules[__name__]
)
solve_rational_inequalities = _r._native_function(
    "solve_rational_inequalities", sys.modules[__name__]
)
reduce_rational_inequalities = _r._native_function(
    "reduce_rational_inequalities", sys.modules[__name__]
)
reduce_abs_inequality = _r._native_function(
    "reduce_abs_inequality", sys.modules[__name__]
)
reduce_abs_inequalities = _r._native_function(
    "reduce_abs_inequalities", sys.modules[__name__]
)
solve_univariate_inequality = _r._native_function(
    "solve_univariate_inequality", sys.modules[__name__]
)
reduce_inequalities = _r._native_function("reduce_inequalities", sys.modules[__name__])
