"""SymPy's ``sympy.simplify._cse_diff``: Jacobians by forward accumulation
over common subexpressions (in Rust)."""

import sys as _sys

import sympy_bela._sympy_bela as _r

_forward_jacobian = _r._native_function("slim_ca1_forward_jacobian", _sys.modules[__name__])
_forward_jacobian_cse = _r._native_function("slim_ca1_forward_jacobian_cse", _sys.modules[__name__])
_forward_jacobian_norm_in_cse_out = _r._native_function("slim_ca1_forward_jacobian_norm_in_cse_out", _sys.modules[__name__])
_remove_cse_from_derivative = _r._native_function("slim_ca1_remove_cse_from_derivative", _sys.modules[__name__])

__all__ = [
    "_forward_jacobian",
    "_forward_jacobian_cse",
    "_forward_jacobian_norm_in_cse_out",
    "_remove_cse_from_derivative",
]
