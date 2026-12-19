"""Refraction and imaging formulas; native Rust."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.geometry.line import Ray3D  # noqa: F401 - live source binding
from sympy_bela.sympy import Float, Matrix, acos, sqrt  # noqa: F401 - live source bindings
from sympy_bela.utilities.iterables import is_sequence  # noqa: F401 - live source binding

__all__ = [  # noqa: RUF022 - source order
    "refraction_angle",
    "deviation",
    "fresnel_coefficients",
    "brewster_angle",
    "critical_angle",
    "lens_makers_formula",
    "mirror_formula",
    "lens_formula",
    "hyperfocal_distance",
    "transverse_magnification",
]


import sys as _sys

mirror_formula = _r._native_function("mirror_formula", _sys.modules[__name__])
lens_formula = _r._native_function("lens_formula", _sys.modules[__name__])
hyperfocal_distance = _r._native_function("hyperfocal_distance", _sys.modules[__name__])
transverse_magnification = _r._native_function(
    "transverse_magnification", _sys.modules[__name__]
)

fresnel_coefficients = _r._native_function(
    "fresnel_coefficients", _sys.modules[__name__]
)
brewster_angle = _r._native_function("brewster_angle", _sys.modules[__name__])
critical_angle = _r._native_function("critical_angle", _sys.modules[__name__])
lens_makers_formula = _r._native_function("lens_makers_formula", _sys.modules[__name__])

refraction_angle = _r._native_function("refraction_angle", _sys.modules[__name__])


deviation = _r._native_function("deviation", _sys.modules[__name__])
