"""Private shared-table constructor codec for tensor fixtures."""

import sys as _sys

import sympy_bela._sympy_bela as _r

new = _r._native_function("sympy_bela._tensor.new", _sys.modules[__name__])
