"""Container/callback transport for nested array-expression indices."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.combinatorics.permutations import Permutation  # noqa: F401
from sympy_bela.core import Tuple  # noqa: F401 - native utility globals

_get_mapping_from_subranks = _r._native_function(
    "_get_mapping_from_subranks", _sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
_build_push_indices_down_func_transformation = _r._native_function(
    "_build_push_indices_down_func_transformation", _sys.modules[__name__]
)
_apply_recursively_over_nested_lists = _r._native_function(
    "_apply_recursively_over_nested_lists", _sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
_apply_permutation_to_list = _r._native_function(
    "_apply_permutation_to_list", _sys.modules[__name__]
)
