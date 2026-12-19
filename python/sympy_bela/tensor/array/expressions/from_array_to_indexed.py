"""Array-to-indexed conversion and its stateful native visitor."""

# Source globals are read by the shared kernels.
# ruff: noqa: F401

import collections.abc
import operator
import sys
from itertools import accumulate

import sympy_bela._sympy_bela as _r
from sympy_bela.concrete.summations import Sum
from sympy_bela.core import Add, Dummy, Mul, Pow
from sympy_bela.tensor.array.expressions.array_expressions import (
    ArrayAdd,
    ArrayContraction,
    ArrayDiagonal,
    ArrayElementwiseApplyFunc,
    ArrayTensorProduct,
    PermuteDims,
    Reshape,
    _ArrayExpr,
    _get_array_element_or_slice,
    get_rank,
    get_shape,
)
from sympy_bela.tensor.array.expressions.utils import _apply_permutation_to_list

__all__ = ["convert_array_to_indexed"]


class _ConvertArrayToIndexed:
    """Stateful visitor which numbers contraction dummies."""


_r._native_install(_ConvertArrayToIndexed, "_ConvertArrayToIndexed")
convert_array_to_indexed = _r._native_function(
    "convert_array_to_indexed", sys.modules[__name__]
)
