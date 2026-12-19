"""SymPy's ``sympy.ntheory.bbp_pi``: hexadecimal digits of pi by the
Bailey-Borwein-Plouffe formula (in Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["pi_hex_digits"]


pi_hex_digits = _r._native_function("pi_hex_digits", sys.modules[__name__])
