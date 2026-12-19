"""SymPy's ``sympy.ntheory.continued_fraction``: continued fractions of
rationals and quadratic irrationals (the periodic expansion of
``(p + s*sqrt(d))/q`` runs in Rust), their convergents and their values."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "continued_fraction",
    "continued_fraction_convergents",
    "continued_fraction_iterator",
    "continued_fraction_periodic",
    "continued_fraction_reduce",
]


def _c():
    import sympy_bela.sympy as c

    return c


continued_fraction = _r._native_function("continued_fraction", sys.modules[__name__])


continued_fraction_periodic = _r._native_function(
    "continued_fraction_periodic", sys.modules[__name__]
)


continued_fraction_reduce = _r._native_function(
    "continued_fraction_reduce", sys.modules[__name__]
)


continued_fraction_iterator = _r._native_function(
    "continued_fraction_iterator", sys.modules[__name__]
)


continued_fraction_convergents = _r._native_function(
    "continued_fraction_convergents", sys.modules[__name__]
)
