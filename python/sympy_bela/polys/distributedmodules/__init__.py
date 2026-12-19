"""Sparse distributed modules (``sympy.polys.distributedmodules``).

Algebraic kernels run in Rust. Structural queries and container reductions
stay in Python to avoid round trips and use its integer accumulator directly.
"""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.polys.distributedmodules import *
from sympy_bela.polys.monomials import monomial_deg  # noqa: F401 - live source binding

_here = _sys.modules[__name__]
sdm_LC = _r._native_function("sdm_LC", _here)
sdm_LM = _r._native_function("sdm_LM", _here)
sdm_LT = _r._native_function("sdm_LT", _here)
sdm_add = _r._native_function("sdm_add", _here)
sdm_deg = _r._native_function("sdm_deg", _here)
sdm_ecart = _r._native_function("sdm_ecart", _here)
sdm_from_dict = _r._native_function("sdm_from_dict", _here)
sdm_monomial_divides = _r._native_function("sdm_monomial_divides", _here)
sdm_mul_term = _r._native_function("sdm_mul_term", _here)
sdm_nf_buchberger = _r._native_function("sdm_nf_buchberger", _here)
sdm_nf_buchberger_reduced = _r._native_function("sdm_nf_buchberger_reduced", _here)
sdm_nf_mora = _r._native_function("sdm_nf_mora", _here)
sdm_sort = _r._native_function("sdm_sort", _here)
sdm_spoly = _r._native_function("sdm_spoly", _here)
sdm_strip = _r._native_function("sdm_strip", _here)
sdm_to_dict = _r._native_function("sdm_to_dict", _here)
sdm_zero = _r._native_function("sdm_zero", _here)
sdm_from_vector = _r._native_function("sdm_from_vector", _here)
sdm_to_vector = _r._native_function("sdm_to_vector", _here)


# Shared-table operations (scaffolded by just/native/new_op.py).
sdm_monomial_deg = _r._native_function("sdm_monomial_deg", _sys.modules[__name__])
