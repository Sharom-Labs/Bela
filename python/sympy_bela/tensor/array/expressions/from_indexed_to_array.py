"""``convert_indexed_to_array`` (``sympy.tensor.array.expressions.
from_indexed_to_array``), native."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["convert_indexed_to_array"]


def _convert_indexed_to_array(expr):
    return _r._native_function("_slim_te1_arrexpr_fn")("_convert_indexed_to_array", expr)


convert_indexed_to_array = _r._native_function(
    "convert_indexed_to_array", sys.modules[__name__]
)
