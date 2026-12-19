"""Native unit conversion utilities."""

import sys as _sys

from sympy_bela import _sympy_bela as _r

_units_convert = _r._native_function("_units_convert", _sys.modules[__name__])
_units_simplify = _r._native_function("_units_simplify", _sys.modules[__name__])
_units_check = _r._native_function("_units_check", _sys.modules[__name__])
_units_conversion_matrix = _r._native_function("_units_conversion_matrix", _sys.modules[__name__])


def convert_to(expr, target_units, unit_system="SI"):
    return _units_convert(expr, target_units, unit_system)


def quantity_simplify(expr, across_dimensions: bool = False, unit_system=None):
    return _units_simplify(expr, across_dimensions, unit_system)


def check_dimensions(expr, unit_system="SI"):
    return _units_check(expr, unit_system)


def _get_conversion_matrix_for_expr(expr, target_units, unit_system):
    return _units_conversion_matrix(expr, target_units, unit_system)
