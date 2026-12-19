"""Native linear recurrence solvers."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["rsolve", "rsolve_hyper", "rsolve_poly", "rsolve_ratio"]


rsolve = _r._native_function("rsolve", sys.modules[__name__])

rsolve_poly = _r._native_function("rsolve_poly", sys.modules[__name__])
rsolve_ratio = _r._native_function("rsolve_ratio", sys.modules[__name__])
rsolve_hyper = _r._native_function("rsolve_hyper", sys.modules[__name__])
