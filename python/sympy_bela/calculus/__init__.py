"""Calculus-related methods (``sympy.calculus``)."""

from .accumulationbounds import AccumBounds
from .euler import euler_equations
from .finite_diff import apply_finite_diff, differentiate_finite, finite_diff_weights
from .singularities import (
    is_decreasing,
    is_increasing,
    is_monotonic,
    is_strictly_decreasing,
    is_strictly_increasing,
    singularities,
)
from .util import (
    is_convex,
    maximum,
    minimum,
    not_empty_in,
    periodicity,
    stationary_points,
)

__all__ = [
    "AccumBounds",
    "apply_finite_diff",
    "differentiate_finite",
    "euler_equations",
    "finite_diff_weights",
    "is_convex",
    "is_decreasing",
    "is_increasing",
    "is_monotonic",
    "is_strictly_decreasing",
    "is_strictly_increasing",
    "maximum",
    "minimum",
    "not_empty_in",
    "periodicity",
    "singularities",
    "stationary_points",
]
