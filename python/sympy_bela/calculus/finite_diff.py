"""Finite difference weights and approximations of derivatives
(``sympy.calculus.finite_diff``); Fornberg's algorithm is in Rust."""

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela import apply_finite_diff, finite_diff_weights
from sympy_bela.core import sympify
from sympy_bela.utilities.iterables import iterable


def _points(points):
    if iterable(points):
        return [sympify(p) for p in points], True
    return sympify(points), False


def _as_finite_diff(derivative, points=1, x0=None, wrt=None):
    """``derivative`` with its derivatives replaced by finite differences
    (see ``Derivative.as_finite_difference``)."""
    p, is_list = _points(points)
    x0 = None if x0 is None else sympify(x0)
    wrt = None if wrt is None else sympify(wrt)
    return _r._as_finite_diff(sympify(derivative), p, is_list, x0, wrt)


differentiate_finite = _r._native_function(
    "differentiate_finite", __import__("sys").modules[__name__]
)

__all__ = [
    "apply_finite_diff",
    "differentiate_finite",
    "finite_diff_weights",
]
