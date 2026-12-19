"""SymPy's ``sympy/liealgebras/cartan_matrix.py``: ``CartanMatrix``."""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r

CartanMatrix = _r._native_function("CartanMatrix", _sys.modules[__name__])
