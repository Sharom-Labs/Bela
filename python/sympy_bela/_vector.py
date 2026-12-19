"""Private shared-table constructor codec for vector fixtures."""

import sys as _sys

import sympy_bela._sympy_bela as _r

new = _r._native_function("_vector.new", _sys.modules[__name__])
