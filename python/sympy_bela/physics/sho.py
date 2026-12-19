"""The 3D isotropic harmonic oscillator; the formulas are native Rust."""

import sys as _sys

from sympy_bela import _sympy_bela as _r

R_nl = _r._native_function("physics.sho.R_nl", _sys.modules[__name__])
E_nl = _r._native_function("physics.sho.E_nl", _sys.modules[__name__])
