"""SymPy's ``sympy.concrete.gosper``: Gosper's algorithm for hypergeometric
summation (in Rust, ``sympy_bela._sympy_bela.concrete``)."""

__all__ = ["gosper_normal", "gosper_sum", "gosper_term"]

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

gosper_sum = _r4n._native_function("gosper_sum", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

gosper_term = _r4n._native_function("gosper_term", _r4sys.modules[__name__])
gosper_normal = _r4n._native_function("gosper_normal", _r4sys.modules[__name__])
