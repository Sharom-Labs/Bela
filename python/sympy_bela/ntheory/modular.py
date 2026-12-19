"""SymPy's ``sympy.ntheory.modular``: the Chinese remainder theorem and
systems of congruences (computed in Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["crt", "crt1", "crt2", "solve_congruence", "symmetric_residue"]


symmetric_residue = _r._native_function("symmetric_residue", sys.modules[__name__])


crt = _r._native_function("crt", sys.modules[__name__])


crt1 = _r._native_function("crt1", sys.modules[__name__])


crt2 = _r._native_function("crt2", sys.modules[__name__])


solve_congruence = _r._native_function("solve_congruence", sys.modules[__name__])
