"""Rational function integration (``sympy.integrals.rationaltools``); the
algorithms are in Rust (``bela_integrals::rationaltools``)."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["log_to_atan", "log_to_real", "ratint", "ratint_logpart", "ratint_ratpart"]


ratint = _r._native_function("ratint", sys.modules[__name__])
ratint_ratpart = _r._native_function("ratint_ratpart", sys.modules[__name__])
ratint_logpart = _r._native_function("ratint_logpart", sys.modules[__name__])
log_to_atan = _r._native_function("log_to_atan", sys.modules[__name__])
log_to_real = _r._native_function("log_to_real", sys.modules[__name__])
