"""``sympy.simplify.sqrtdenest``: ``sqrtdenest`` and its helpers (in Rust,
``sympy_bela._sympy_bela.simplify``)."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r
from sympy_bela._sympy_bela.simplify import (  # noqa: F401 - public and internal re-exports
    _sqrt_match,
    _sqrt_numeric_denest,
    _subsets,
    is_algebraic,
    is_sqrt,
    sqrtdenest,
)

__all__ = ["is_algebraic", "is_sqrt", "sqrt_depth", "sqrtdenest"]

sqrt_depth = _native_r._native_function("sqrt_depth", _native_sys.modules[__name__])
sqrt_biquadratic_denest = _native_r._native_function(
    "sqrt_biquadratic_denest", _native_sys.modules[__name__]
)
