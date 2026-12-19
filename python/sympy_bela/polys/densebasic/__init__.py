"""Basic tools for dense polynomials (``sympy.polys.densebasic``); they
run in Rust (``sympy_bela._sympy_bela.polys.densebasic``)."""

from sympy_bela._sympy_bela.polys.densebasic import *

# SymPy exports these spellings as the same function object.
dup_LC = dmp_LC = poly_LC
dup_TC = dmp_TC = poly_TC
