"""Logic for applying operators to states."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["qapply"]

qapply = _r._native_function("qapply", sys.modules[__name__])
