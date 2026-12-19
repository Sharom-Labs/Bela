"""``sympy.simplify.simplify``: ``simplify``, ``nsimplify``,
``signsimp``, ``nc_simplify``, ``logcombine``, ``posify``, ``nfloat``,
``besselsimp``, ``hypersimp``, ``hypersimilar``, ``separatevars``,
``inversecombine``, ``kroneckersimp``, ``factor_nc`` and ``clear_coefficients``
(the work is in Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.simplify import (
    besselsimp,
    clear_coefficients,
    hypersimilar,
    hypersimp,
    inversecombine,
    kroneckersimp,
    logcombine,
    nc_simplify,
    nfloat,
    nsimplify,
    nthroot,
    posify,
    separatevars,
    signsimp,
    simplify,
)
from sympy_bela.core.exprtools import factor_nc
from sympy_bela.core.traversal import _moved
from sympy_bela.core.traversal import bottom_up as _bottom_up
from sympy_bela.core.traversal import walk as _walk

bottom_up = _moved(
    _bottom_up,
    "sympy.simplify.simplify",
    "the top-level sympy namespace, like\n\n        sympy.bottom_up",
)
walk = _moved(_walk, "sympy.simplify.simplify", "sympy.core.traversal.walk")

__all__ = [
    "besselsimp",
    "clear_coefficients",
    "factor_nc",
    "hypersimilar",
    "hypersimp",
    "inversecombine",
    "kroneckersimp",
    "logcombine",
    "nc_simplify",
    "nfloat",
    "nsimplify",
    "nthroot",
    "posify",
    "separatevars",
    "signsimp",
    "simplify",
]


dotprodsimp = _r._native_function("dotprodsimp", sys.modules[__name__])

factor_sum = _r._native_function("factor_sum", sys.modules[__name__])

sum_add = _r._native_function("sum_add", sys.modules[__name__])
product_mul = _r._native_function("product_mul", sys.modules[__name__])
