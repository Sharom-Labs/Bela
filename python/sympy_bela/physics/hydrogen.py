"""The hydrogen atom; the formulas are native Rust."""

import sys as _sys

from sympy_bela import _sympy_bela as _r

R_nl = _r._native_function("physics.hydrogen.R_nl", _sys.modules[__name__])
Psi_nlm = _r._native_function("physics.hydrogen.Psi_nlm", _sys.modules[__name__])
E_nl = _r._native_function("physics.hydrogen.E_nl", _sys.modules[__name__])
E_nl_dirac = _r._native_function("physics.hydrogen.E_nl_dirac", _sys.modules[__name__])
