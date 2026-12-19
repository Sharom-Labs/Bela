"""Discrete Fourier, number theoretic, Walsh-Hadamard and Mobius transforms
(``sympy.discrete.transforms``), from the shared operation table."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "fft",
    "fwht",
    "ifft",
    "ifwht",
    "intt",
    "inverse_mobius_transform",
    "mobius_transform",
    "ntt",
]

_module = sys.modules[__name__]
fft = _r._native_function("fft", _module)
ifft = _r._native_function("ifft", _module)
ntt = _r._native_function("ntt", _module)
intt = _r._native_function("intt", _module)
fwht = _r._native_function("fwht", _module)
ifwht = _r._native_function("ifwht", _module)
mobius_transform = _r._native_function("mobius_transform", _module)
inverse_mobius_transform = _r._native_function("inverse_mobius_transform", _module)
del _module
