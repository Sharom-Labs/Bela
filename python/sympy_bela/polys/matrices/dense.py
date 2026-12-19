"""SymPy's ``sympy.polys.matrices.dense``: the in-place ``ddm_*`` functions
on lists of rows (Rust: ``sympy_bela._sympy_bela.polys.matrices.dense``)."""

# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.matrices.dense import *

ddm_transpose = _r._native_function("ddm_transpose", _sys.modules[__name__])
ddm_iadd = _r._native_function("ddm_iadd", _sys.modules[__name__])
ddm_isub = _r._native_function("ddm_isub", _sys.modules[__name__])
ddm_ineg = _r._native_function("ddm_ineg", _sys.modules[__name__])
ddm_imul = _r._native_function("ddm_imul", _sys.modules[__name__])
ddm_irmul = _r._native_function("ddm_irmul", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
ddm_berk = _r._native_function("ddm_berk", _sys.modules[__name__])
ddm_idet = _r._native_function("ddm_idet", _sys.modules[__name__])
ddm_iinv = _r._native_function("ddm_iinv", _sys.modules[__name__])
ddm_ilu_split = _r._native_function("ddm_ilu_split", _sys.modules[__name__])
ddm_irref_den = _r._native_function("ddm_irref_den", _sys.modules[__name__])
