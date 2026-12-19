"""SymPy's ``sympy.polys.matrices.normalforms``: Smith and Hermite normal
forms (Rust: ``sympy_bela._sympy_bela.polys.matrices.normalforms``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.polys.matrices.normalforms import *

_here = sys.modules[__name__]
smith_normal_form = _r._native_function("dm_normalforms.smith_normal_form", _here)
is_smith_normal_form = _r._native_function("dm_normalforms.is_smith_normal_form", _here)
invariant_factors = _r._native_function("dm_normalforms.invariant_factors", _here)
smith_normal_decomp = _r._native_function("dm_normalforms.smith_normal_decomp", _here)
hermite_normal_form = _r._native_function("dm_normalforms.hermite_normal_form", _here)


# Shared-table operations (scaffolded by just/native/new_op.py).
add_columns = _r._native_function("add_columns", sys.modules[__name__])
