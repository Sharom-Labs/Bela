"""Linear recurrences (``sympy.discrete.recurrences``), from the shared
operation table."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "linrec",
    "linrec_coeffs",
]

_module = sys.modules[__name__]
linrec = _r._native_function("linrec", _module)
linrec_coeffs = _r._native_function("linrec_coeffs", _module)
del _module
