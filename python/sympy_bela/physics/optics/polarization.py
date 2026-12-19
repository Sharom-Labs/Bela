"""Polarization optics; the matrices are built in native Rust."""

from sympy_bela import _sympy_bela as _r

__all__ = [  # noqa: RUF022 - source order
    "jones_vector",
    "stokes_vector",
    "jones_2_stokes",
    "linear_polarizer",
    "phase_retarder",
    "half_wave_retarder",
    "quarter_wave_retarder",
    "transmissive_filter",
    "reflective_filter",
    "mueller_matrix",
    "polarizing_beam_splitter",
]


def _mutable(name, *args):
    return _r._native_function("_slim_ph1_optics", _sys.modules[__name__])(name, args).as_mutable()


import sys as _sys

jones_vector = _r._native_function("jones_vector", _sys.modules[__name__])
stokes_vector = _r._native_function("stokes_vector", _sys.modules[__name__])
jones_2_stokes = _r._native_function("jones_2_stokes", _sys.modules[__name__])
linear_polarizer = _r._native_function("linear_polarizer", _sys.modules[__name__])
phase_retarder = _r._native_function("phase_retarder", _sys.modules[__name__])
half_wave_retarder = _r._native_function("half_wave_retarder", _sys.modules[__name__])
quarter_wave_retarder = _r._native_function(
    "quarter_wave_retarder", _sys.modules[__name__]
)
transmissive_filter = _r._native_function("transmissive_filter", _sys.modules[__name__])
reflective_filter = _r._native_function("reflective_filter", _sys.modules[__name__])
polarizing_beam_splitter = _r._native_function(
    "polarizing_beam_splitter", _sys.modules[__name__]
)
mueller_matrix = _r._native_function("mueller_matrix", _sys.modules[__name__])
