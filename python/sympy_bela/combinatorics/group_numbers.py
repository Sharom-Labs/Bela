"""Facts about the groups of a given order
(``sympy.combinatorics.group_numbers``), computed in Rust
(``bela_combinatorics::group_numbers``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.ntheory._util import as_int as as_int

__all__ = [
    "groups_count",
    "is_abelian_number",
    "is_cyclic_number",
    "is_nilpotent_number",
]


is_nilpotent_number = _r._native_function("is_nilpotent_number", sys.modules[__name__])


is_abelian_number = _r._native_function("is_abelian_number", sys.modules[__name__])


is_cyclic_number = _r._native_function("is_cyclic_number", sys.modules[__name__])


_holder_formula = _r._native_function("_holder_formula", sys.modules[__name__])


groups_count = _r._native_function("groups_count", sys.modules[__name__])
