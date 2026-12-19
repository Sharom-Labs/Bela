"""Sparse ordinary and Puiseux power series, served by the shared table."""

from sympy_bela._sympy_bela.polys import ring_series as _rs
from sympy_bela._sympy_bela.polys.ring_series import *

_atan = _rs._atan
_atanh = _rs._atanh
_get_constant_term = _rs._get_constant_term
_has_constant_term = _rs._has_constant_term
_invert_monoms = _rs._invert_monoms
_series_inversion1 = _rs._series_inversion1
_tan1 = _rs._tan1
_tanh = _rs._tanh


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r

rs_series = _r._native_function("rs_series", _sys.modules[__name__])
