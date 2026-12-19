"""SymPy's ``sympy.series.acceleration``: ``richardson`` and ``shanks``,
computed in Rust."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r

__all__ = ["richardson", "shanks"]

richardson = _native_r._native_function("richardson", _native_sys.modules[__name__])
shanks = _native_r._native_function("shanks", _native_sys.modules[__name__])
