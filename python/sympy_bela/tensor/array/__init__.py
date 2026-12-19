"""Explicit N-dimensional arrays and tensor operations."""

from .array_comprehension import ArrayComprehension, ArrayComprehensionMap
from .arrayop import (
    derive_by_array,
    permutedims,
    tensorcontraction,
    tensordiagonal,
    tensorproduct,
)
from .dense_ndim_array import (
    Array,
    DenseNDimArray,
    ImmutableDenseNDimArray,
    MutableDenseNDimArray,
)
from .immutable_ndim_array import ImmutableNDimArray  # noqa: F401
from .mutable_ndim_array import MutableNDimArray  # noqa: F401
from .ndim_array import ArrayKind, NDimArray
from .sparse_ndim_array import (
    ImmutableSparseNDimArray,
    MutableSparseNDimArray,
    SparseNDimArray,
)

__all__ = [
    "Array",
    "ArrayComprehension",
    "ArrayComprehensionMap",
    "ArrayKind",
    "DenseNDimArray",
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
    "NDimArray",
    "SparseNDimArray",
    "derive_by_array",
    "permutedims",
    "tensorcontraction",
    "tensordiagonal",
    "tensorproduct",
]
