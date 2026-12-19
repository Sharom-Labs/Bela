"""Singularities and monotonicity of functions
(``sympy.calculus.singularities``): shared native operations."""

import sympy_bela._sympy_bela as _r
import sympy_bela.sets  # noqa: F401 (registers S.Reals)
from sympy_bela._sympy_bela import (
    is_decreasing,
    is_increasing,
    is_monotonic,
    is_strictly_decreasing,
    is_strictly_increasing,
    singularities,
)

monotonicity_helper = _r._native_function(
    "monotonicity_helper", __import__("sys").modules[__name__]
)


__all__ = [
    "is_decreasing",
    "is_increasing",
    "is_monotonic",
    "is_strictly_decreasing",
    "is_strictly_increasing",
    "singularities",
]
