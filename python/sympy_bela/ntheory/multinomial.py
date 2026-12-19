"""SymPy's ``sympy.ntheory.multinomial``: tables of binomial and
multinomial coefficients (computed in Rust, in SymPy's dict order)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "binomial_coefficients",
    "binomial_coefficients_list",
    "multinomial_coefficients",
    "multinomial_coefficients_iterator",
]


binomial_coefficients = _r._native_function(
    "binomial_coefficients", sys.modules[__name__]
)


binomial_coefficients_list = _r._native_function(
    "binomial_coefficients_list", sys.modules[__name__]
)


multinomial_coefficients = _r._native_function(
    "multinomial_coefficients", sys.modules[__name__]
)


multinomial_coefficients_iterator = _r._native_function(
    "multinomial_coefficients_iterator", sys.modules[__name__]
)
