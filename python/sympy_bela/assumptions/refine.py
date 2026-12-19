"""``sympy.assumptions.refine``: simplify an expression using assumptions,
in Rust (``bela_assumptions::refine``, the shared table's
``refine``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["refine"]

refine = _r._native_function("refine", sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

refine_Pow = _r4n._native_function("refine_Pow", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

refine_abs = _r4n._native_function("refine_abs", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

refine_arg = _r4n._native_function("refine_arg", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

refine_atan2 = _r4n._native_function("refine_atan2", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

refine_im = _r4n._native_function("refine_im", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

refine_re = _r4n._native_function("refine_re", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

refine_sign = _r4n._native_function("refine_sign", _r4sys.modules[__name__])

refine_matrixelement = _r4n._native_function(
    "refine_matrixelement", _r4sys.modules[__name__]
)
