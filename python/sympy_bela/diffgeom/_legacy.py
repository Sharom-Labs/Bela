"""Native helper bindings; no differential-geometry behaviour lives here."""

import sys

from sympy_bela import _sympy_bela

new = _sympy_bela._native_function("_slim_lv1_dg_new", sys.modules[__name__])
call = _sympy_bela._native_function("_slim_lv1_dg_call", sys.modules[__name__])
rewrite = _sympy_bela._native_function("_slim_lv1_dg_rewrite", sys.modules[__name__])
# Keep PyO3's primitive String extraction (including its exact failures).
text = _sympy_bela._dg_str
rn = _sympy_bela._native_function("_slim_lv1_dg_rn", sys.modules[__name__])
