"""Shared exact lattice reduction over owned dense domain matrices."""

import sys

from sympy_bela._sympy_bela import _native_function
from sympy_bela._sympy_bela.polys.matrices.lll import _ddm_lll

ddm_lll = _native_function("ddm_lll", sys.modules[__name__])
ddm_lll_transform = _native_function("ddm_lll_transform", sys.modules[__name__])

__all__ = ["_ddm_lll", "ddm_lll", "ddm_lll_transform"]
