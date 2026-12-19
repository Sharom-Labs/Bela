"""The named permutation groups (``sympy.combinatorics.named_groups``),
built in Rust with the properties SymPy presets on them."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela.combinatorics.perm_groups  # noqa: F401  (registers the classes)
from sympy_bela.combinatorics.group_constructs import DirectProduct

__all__ = [
    "AbelianGroup",
    "AlternatingGroup",
    "CyclicGroup",
    "DihedralGroup",
    "DirectProduct",
    "RubikGroup",
    "SymmetricGroup",
]

_M = sys.modules[__name__]

AbelianGroup = _r._native_function("AbelianGroup", _M)
AlternatingGroup = _r._native_function("AlternatingGroup", _M)
CyclicGroup = _r._native_function("CyclicGroup", _M)
DihedralGroup = _r._native_function("DihedralGroup", _M)
SymmetricGroup = _r._native_function("SymmetricGroup", _M)
RubikGroup = _r._native_function("RubikGroup", _M)
set_symmetric_group_properties = _r._native_function(
    "set_symmetric_group_properties", _M
)
set_alternating_group_properties = _r._native_function(
    "set_alternating_group_properties", _M
)
