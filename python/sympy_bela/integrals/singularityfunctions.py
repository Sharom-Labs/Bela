"""Integration of ``SingularityFunction``
(``sympy.integrals.singularityfunctions``); the algorithm is in Rust
(``bela_integrals::singularityfunctions``)."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["singularityintegrate"]


singularityintegrate = _r._native_function(
    "singularityintegrate", sys.modules[__name__]
)
