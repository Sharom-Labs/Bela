"""SymPy's ``sympy.concrete.delta``: sums and products containing the
Kronecker delta (in Rust, ``sympy_bela._sympy_bela.concrete``)."""

from sympy_bela._sympy_bela.concrete import _extract_delta, _simplify_delta

__all__ = ["_extract_delta", "_simplify_delta", "deltaproduct", "deltasummation"]

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

deltaproduct = _r4n._native_function("deltaproduct", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

deltasummation = _r4n._native_function("deltasummation", _r4sys.modules[__name__])
