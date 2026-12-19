"""Integration of products of powers of ``sin`` and ``cos``
(``sympy.integrals.trigonometry``); the algorithm is in Rust
(``bela_integrals::trigonometry``)."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["trigintegrate"]


trigintegrate = _r._native_function("trigintegrate", sys.modules[__name__])
