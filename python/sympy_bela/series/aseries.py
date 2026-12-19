"""Asymptotic-series wrapper over the shared Expr.aseries kernel."""

import sys

import sympy_bela._sympy_bela as _r

aseries = _r._native_function("aseries", sys.modules[__name__])

__all__ = ["aseries"]
