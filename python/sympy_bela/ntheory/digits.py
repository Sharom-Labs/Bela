"""SymPy's ``sympy.ntheory.digits``: the digits of an integer in a base."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["count_digits", "digits", "is_palindromic"]


digits = _r._native_function("digits", sys.modules[__name__])


count_digits = _r._native_function("count_digits", sys.modules[__name__])


is_palindromic = _r._native_function("is_palindromic", sys.modules[__name__])
