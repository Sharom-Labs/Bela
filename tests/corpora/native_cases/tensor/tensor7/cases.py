"""Tensor leaves preserve the original receiver, including bare held calls."""

from _native_case_types import AV, ST

from _native_cases_data.tensor.tensor5.cases import a
from _native_cases_data.tensor.tensor5.cases import a as tensor_a

CASES = [
    ("Tensor.as_base_exp", [a], {}),
    ("Tensor.sorted_components", [a], {}),
    ("Tensor.split", [a], {}),
    ("Tensor.get_indices", [a], {}),
    ("Tensor.as_base_exp", [7], {}),
    ("Tensor.sorted_components", [None], {}),
]

for kind in (
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
):
    a = AV(kind, ("1", "2"), (2,), (0, 1) if "Sparse" in kind else None)
    operation = (
        "ImmutableNDimArray.as_immutable"
        if kind.startswith("Immutable")
        else "MutableNDimArray.as_mutable"
    )
    CASES.append((operation, [a], {}))
CASES.extend(
    [
        ("ImmutableNDimArray.as_immutable", [7], {}),
        ("MutableNDimArray.as_mutable", [None], {}),
    ]
)

CASES.extend(
    [
        ("get_coeff", [tensor_a], {}),
        ("get_coeff", [ST("tensor.tensor.tensor_mul", 2, tensor_a)], {}),
        ("get_coeff", [7], {}),
        ("get_coeff", [None], {}),
    ]
)
