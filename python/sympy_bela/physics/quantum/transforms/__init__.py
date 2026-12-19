"""The constructor postprocessors of quantum products (applied natively
by every ``Mul`` and ``Pow``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r

_postprocess_state_mul = _r._native_function(
    "_postprocess_state_mul", _sys.modules[__name__]
)
_postprocess_state_pow = _r._native_function(
    "_postprocess_state_pow", _sys.modules[__name__]
)
