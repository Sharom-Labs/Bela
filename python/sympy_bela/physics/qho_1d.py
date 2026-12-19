"""The 1D quantum harmonic oscillator; the formulas are native Rust."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.quantum.constants import hbar  # noqa: F401 - live native module constant

psi_n = _r._native_function("psi_n", _sys.modules[__name__])
E_n = _r._native_function("E_n", _sys.modules[__name__])
coherent_state = _r._native_function("coherent_state", _sys.modules[__name__])
