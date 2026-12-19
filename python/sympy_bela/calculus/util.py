"""Domains, ranges, periods and extrema of functions
(``sympy.calculus.util``); the computations are in Rust."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela.sets  # noqa: F401 (registers S.Reals)
from sympy_bela._sympy_bela import (
    continuous_domain,
    function_range,
    lcim,
    maximum,
    minimum,
    not_empty_in,
    periodicity,
    stationary_points,
)

from .accumulationbounds import AccumBounds, AccumulationBounds  # noqa: F401
from .singularities import singularities  # noqa: F401

is_convex = _r._native_function("is_convex", sys.modules[__name__])


__all__ = [
    "continuous_domain",
    "function_range",
    "is_convex",
    "lcim",
    "maximum",
    "minimum",
    "not_empty_in",
    "periodicity",
    "stationary_points",
]
