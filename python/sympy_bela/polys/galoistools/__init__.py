"""Dense polynomials over finite fields (``sympy.polys.galoistools``); they
run in Rust (``sympy_bela._sympy_bela.polys.galoistools``)."""

# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.galoistools import *
from sympy_bela._sympy_bela.polys.galoistools import _csolve_prime_las_vegas  # noqa: F401

gf_int = _r._native_function("gf_int", _sys.modules[__name__])
gf_to_int_poly = _r._native_function("gf_to_int_poly", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
gf_trunc = _r._native_function("gf_trunc", _sys.modules[__name__])
gf_from_int_poly = _r._native_function("gf_from_int_poly", _sys.modules[__name__])
