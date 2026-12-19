"""Indexed expressions, contraction analysis, and dense N-dimensional arrays."""

from sympy_bela.tensor.array import Array, ImmutableDenseNDimArray, NDimArray
from sympy_bela.tensor.functions import shape
from sympy_bela.tensor.index_methods import get_contraction_structure, get_indices
from sympy_bela.tensor.indexed import Idx, Indexed, IndexedBase

__all__ = [
    "Array",
    "Idx",
    "ImmutableDenseNDimArray",
    "Indexed",
    "IndexedBase",
    "NDimArray",
    "get_contraction_structure",
    "get_indices",
    "shape",
]
from sympy_bela.tensor.array import (
    ImmutableSparseNDimArray,
    MutableDenseNDimArray,
    MutableSparseNDimArray,
    derive_by_array,
    permutedims,
    tensorcontraction,
    tensordiagonal,
    tensorproduct,
)

__all__ += [
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
    "derive_by_array",
    "permutedims",
    "tensorcontraction",
    "tensordiagonal",
    "tensorproduct",
]

from sympy_bela.tensor.array import DenseNDimArray, SparseNDimArray

__all__ += ["DenseNDimArray", "SparseNDimArray"]
