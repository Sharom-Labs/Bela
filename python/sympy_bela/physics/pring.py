"""The particle on a ring; the formulas are native Rust."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.quantum.constants import hbar  # noqa: F401 - live native module metadata

wavefunction = _r._native_function("wavefunction", _sys.modules[__name__])

energy = _r._native_function("energy", _sys.modules[__name__])
