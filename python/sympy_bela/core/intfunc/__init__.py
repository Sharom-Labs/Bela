"""SymPy's ``sympy.core.intfunc``: integer functions.

The functions are Rust (``sympy_bela._sympy_bela.core.intfunc``).
"""

from __future__ import annotations

import sys as _speed_sys

# SymPy's alias of the builtin gcd.
from math import gcd as igcd2  # noqa: F401

from sympy_bela import _sympy_bela as _speed_r
from sympy_bela._sympy_bela.core.intfunc import (  # noqa: F401
    _as_int,
    _multiplicity,
)

ilcm = _speed_r._native_function("ilcm", _speed_sys.modules[__name__])
igcd_lehmer = _speed_r._native_function("igcd_lehmer", _speed_sys.modules[__name__])
igcdex = _speed_r._native_function("igcdex", _speed_sys.modules[__name__])
integer_nthroot = _speed_r._native_function(
    "integer_nthroot", _speed_sys.modules[__name__]
)
integer_log = _speed_r._native_function("integer_log", _speed_sys.modules[__name__])
isqrt = _speed_r._native_function("isqrt", _speed_sys.modules[__name__])
num_digits = _speed_r._native_function("num_digits", _speed_sys.modules[__name__])
trailing = _speed_r._native_function("trailing", _speed_sys.modules[__name__])
mod_inverse = _speed_r._native_function("mod_inverse", _speed_sys.modules[__name__])
del _speed_r, _speed_sys

# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.numbers")

import sys as _h4sys

from sympy_bela import _sympy_bela as _h4

igcd = _h4._native_function("igcd", _h4sys.modules[__name__])
del _h4, _h4sys
