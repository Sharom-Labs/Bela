"""SymPy's ``sympy.ntheory.egyptian_fraction``: a positive rational as a
sum of distinct unit fractions (the algorithms run in Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["egyptian_fraction"]

egyptian_fraction = _r._native_function("egyptian_fraction", sys.modules[__name__])
egypt_greedy = _r._native_function("egypt_greedy", sys.modules[__name__])
egypt_graham_jewett = _r._native_function("egypt_graham_jewett", sys.modules[__name__])
egypt_takenouchi = _r._native_function("egypt_takenouchi", sys.modules[__name__])
egypt_golomb = _r._native_function("egypt_golomb", sys.modules[__name__])
egypt_harmonic = _r._native_function("egypt_harmonic", sys.modules[__name__])
