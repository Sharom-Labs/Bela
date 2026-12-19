"""SymPy's ``sympy.core.exprtools``."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.core.exprtools import (  # noqa: F401
    Factors,
    Term,
)
from sympy_bela.core.sympify import sympify

# Shared native operations.
factor_terms = _r._native_function("factor_terms", sys.modules[__name__])
gcd_terms = _r._native_function("gcd_terms", sys.modules[__name__])
_gcd_terms = _r._native_function("_gcd_terms", sys.modules[__name__])
_monotonic_sign = _r._native_function("_monotonic_sign", sys.modules[__name__])


def _mask_nc(eq, name=None):
    """``_mask_nc(eq, name)``: ``(expr, {dummy: original}, nc_symbols)``,
    the noncommutative objects of ``eq`` replaced by dummies."""
    expr, reps, nc = _r._mask_nc(sympify(eq), name)
    return expr, dict(reps), nc


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.parameters")

decompose_power = _r._native_function(
    "decompose_power", __import__("sys").modules[__name__]
)
decompose_power_rat = _r._native_function(
    "decompose_power_rat", __import__("sys").modules[__name__]
)
factor_nc = _r._native_function("factor_nc", __import__("sys").modules[__name__])

_r._native_install(Factors, "Factors")
