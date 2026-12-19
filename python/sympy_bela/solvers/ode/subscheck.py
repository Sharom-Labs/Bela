"""Shared native ODE solution checks."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["checkodesol", "checksysodesol", "sub_func_doit"]

checkodesol = _r._native_function("checkodesol", sys.modules[__name__])
checksysodesol = _r._native_function("checksysodesol", sys.modules[__name__])
sub_func_doit = _r._native_function("sub_func_doit", sys.modules[__name__])
