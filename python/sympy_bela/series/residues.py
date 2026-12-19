"""SymPy's ``sympy.series.residues``: ``residue``, computed in Rust."""

import sys

import sympy_bela._sympy_bela as _r

residue = _r._native_function("residue", sys.modules[__name__])

__all__ = ["residue"]
