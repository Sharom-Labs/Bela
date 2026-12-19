"""Integration of ``DiracDelta`` (``sympy.integrals.deltafunctions``); the
algorithms are in Rust (``bela_integrals::deltafunctions``)."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["change_mul", "deltaintegrate"]


change_mul = _r._native_function("change_mul", sys.modules[__name__])
deltaintegrate = _r._native_function("deltaintegrate", sys.modules[__name__])
