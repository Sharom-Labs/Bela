"""SymPy's ``sympy.functions.special.bsplines``: B-splines and spline
interpolation (computed in Rust, ``bela_special::bsplines``)."""

__all__ = ["bspline_basis", "bspline_basis_set", "interpolating_spline"]

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

bspline_basis = _f4._native_function("bspline_basis", _f4sys.modules[__name__])
bspline_basis_set = _f4._native_function("bspline_basis_set", _f4sys.modules[__name__])
interpolating_spline = _f4._native_function(
    "interpolating_spline", _f4sys.modules[__name__]
)
del _f4, _f4sys
