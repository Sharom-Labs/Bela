"""The dispersion of polynomials (``sympy.polys.dispersion``): operations of
the shared native table (``Context::poly_dispersionset``)."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["dispersion", "dispersionset"]


dispersionset = _r._native_function("dispersionset", sys.modules[__name__])


dispersion = _r._native_function("dispersion", sys.modules[__name__])
