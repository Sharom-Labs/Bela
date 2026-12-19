"""SymPy's ``sympy/liealgebras/dynkin_diagram.py``: ``DynkinDiagram``."""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r

DynkinDiagram = _r._native_function("DynkinDiagram", _sys.modules[__name__])
