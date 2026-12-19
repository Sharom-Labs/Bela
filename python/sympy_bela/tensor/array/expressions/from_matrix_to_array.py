"""``convert_matrix_to_array`` (``sympy.tensor.array.expressions.
from_matrix_to_array``), native."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["convert_matrix_to_array"]


convert_matrix_to_array = _r._native_function(
    "convert_matrix_to_array", sys.modules[__name__]
)
