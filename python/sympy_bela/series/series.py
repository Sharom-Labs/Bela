"""SymPy's ``sympy.series.series``: ``series``, an operation of the shared
native API (``bela_native``)."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["series"]

series = _r._native_function("series", sys.modules[__name__])
