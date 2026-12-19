"""The heuristic Risch algorithm (``sympy.integrals.heurisch``); the
algorithm is in Rust (``bela_integrals::heurisch``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core.symbol import Dummy  # noqa: F401 -- live source binding
from sympy_bela.functions.special.bessel import (  # noqa: F401 -- live source bindings
    besseli,
    besselj,
    besselk,
    bessely,
    hankel1,
    hankel2,
    jn,
    yn,
)
from sympy_bela.polys.polytools import cancel  # noqa: F401 -- live source binding

__all__ = ["components", "heurisch", "heurisch_wrapper"]


components = _r._native_function("components", sys.modules[__name__])
heurisch = _r._native_function("heurisch", sys.modules[__name__])
heurisch_wrapper = _r._native_function("heurisch_wrapper", sys.modules[__name__])


class BesselTable:
    """Derivatives of adjacent-order Bessel functions in terms of each other."""


_r._native_install(BesselTable, "BesselTable")

_bessel_table = None


class DiffCache:
    """Derivatives sharing adjacent-order Bessel functions and a live cache."""


_r._native_install(DiffCache, "DiffCache")
