"""SymPy's ``sympy.series.kauers``: ``finite_diff`` and
``finite_diff_kauers``, computed in Rust."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r

__all__ = ["finite_diff", "finite_diff_kauers"]

finite_diff = _native_r._native_function("finite_diff", _native_sys.modules[__name__])
finite_diff_kauers = _native_r._native_function(
    "finite_diff_kauers", _native_sys.modules[__name__]
)
