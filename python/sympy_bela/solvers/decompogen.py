"""SymPy's ``sympy.solvers.decompogen``: functional decomposition and
composition (in Rust, ``bela_core::build::decompogen``)."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["compogen", "decompogen"]


decompogen = _r._native_function("decompogen", sys.modules[__name__])
compogen = _r._native_function("compogen", sys.modules[__name__])
