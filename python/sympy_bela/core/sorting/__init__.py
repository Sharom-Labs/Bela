"""SymPy's ``sympy.core.sorting``: canonical expression ordering."""

from __future__ import annotations

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.core.sorting import *

default_sort_key = _r._native_function("default_sort_key", _sys.modules[__name__])

# The core modules after this one, loaded in order.
__import__("sympy_bela.core.evalf")


ordered = _r._native_function("ordered", _sys.modules[__name__])
_nodes = _r._native_function("_nodes", _sys.modules[__name__])
