"""Convolutions of discrete sequences (``sympy.discrete.convolutions``),
from the shared operation table."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "convolution",
    "convolution_fft",
    "convolution_fwht",
    "convolution_int",
    "convolution_ntt",
    "convolution_subset",
    "covering_product",
    "intersecting_product",
]

_module = sys.modules[__name__]
convolution = _r._native_function("convolution", _module)
convolution_fft = _r._native_function("convolution_fft", _module)
convolution_ntt = _r._native_function("convolution_ntt", _module)
convolution_fwht = _r._native_function("convolution_fwht", _module)
convolution_subset = _r._native_function("convolution_subset", _module)
covering_product = _r._native_function("covering_product", _module)
intersecting_product = _r._native_function("intersecting_product", _module)
convolution_int = _r._native_function("convolution_int", _module)
del _module
