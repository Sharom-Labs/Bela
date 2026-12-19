"""SymPy's ``sympy.series.approximants``: ``approximants``, computed in
Rust."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r

__all__ = ["approximants"]


approximants = _native_r._native_function("approximants", _native_sys.modules[__name__])
