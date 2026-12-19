"""The Risch differential equation (``sympy.integrals.rde``); the
algorithms are in Rust (``bela_integrals::rde``)."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r

__all__ = [
    "bound_degree",
    "cancel_exp",
    "cancel_primitive",
    "no_cancel_b_large",
    "no_cancel_b_small",
    "no_cancel_equal",
    "normal_denom",
    "order_at",
    "order_at_oo",
    "rischDE",
    "solve_poly_rde",
    "spde",
    "special_denom",
    "weak_normalizer",
]


order_at = _native_r._native_function("order_at", _native_sys.modules[__name__])
order_at_oo = _native_r._native_function("order_at_oo", _native_sys.modules[__name__])

weak_normalizer = _native_r._native_function(
    "rde.weak_normalizer", _native_sys.modules[__name__]
)
normal_denom = _native_r._native_function(
    "rde.normal_denom", _native_sys.modules[__name__]
)
special_denom = _native_r._native_function(
    "rde.special_denom", _native_sys.modules[__name__]
)
bound_degree = _native_r._native_function(
    "rde.bound_degree", _native_sys.modules[__name__]
)
spde = _native_r._native_function("rde.spde", _native_sys.modules[__name__])
no_cancel_b_large = _native_r._native_function(
    "rde.no_cancel_b_large", _native_sys.modules[__name__]
)
no_cancel_b_small = _native_r._native_function(
    "rde.no_cancel_b_small", _native_sys.modules[__name__]
)
no_cancel_equal = _native_r._native_function(
    "rde.no_cancel_equal", _native_sys.modules[__name__]
)
cancel_primitive = _native_r._native_function(
    "rde.cancel_primitive", _native_sys.modules[__name__]
)
cancel_exp = _native_r._native_function("rde.cancel_exp", _native_sys.modules[__name__])
solve_poly_rde = _native_r._native_function(
    "rde.solve_poly_rde", _native_sys.modules[__name__]
)
rischDE = _native_r._native_function("rde.rischDE", _native_sys.modules[__name__])
