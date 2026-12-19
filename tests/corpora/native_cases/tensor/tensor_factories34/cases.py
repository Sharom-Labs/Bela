"""Reserved tensor module factories, exercised through the shared C table."""

from _native_case_types import AV, ST, E, M, T

L = ST("tensor.tensor.TensorIndexType", E("L"), E("L"), 4)
CASES = [
    ("tensor_indices", [T("i"), L], {}),
    ("tensor_indices", [], {"s": T("i:3"), "typ": L}),
    ("tensor_indices", [T("a:c"), L], {}),
    ("tensor_indices", [T("i:0"), L], {}),
    ("tensor_indices", [3, L], {}),
    ("tensor_indices", [T("i,,j"), L], {}),
    ("tensorproduct", [], {}),
    ("tensorproduct", [2], {}),
    ("tensorproduct", [2, 3], {}),
    ("tensorproduct", [E("x"), 2], {}),
    ("tensorproduct", [[1, 2]], {}),
    ("tensorproduct", [[[1, 2], [3, 4]], [E("x"), E("y")]], {}),
    ("tensorproduct", [[1, 2], [3, 4], [5, 6]], {}),
    ("tensorproduct", [M("((1, 2),)"), [3, 4]], {}),
    ("tensorproduct", [AV("MutableDenseNDimArray", ("1", "2"), (2,)), 3], {}),
    ("tensorproduct", [AV("MutableSparseNDimArray", ("2",), (2,), (1,)), 3], {}),
    (
        "tensorproduct",
        [
            AV("ImmutableSparseNDimArray", ("2",), (2,), (1,)),
            AV("MutableSparseNDimArray", ("3",), (2,), (0,)),
        ],
        {},
    ),
    (
        "tensorproduct",
        [
            ST("tensor.array.expressions.array_expressions.ArraySymbol", E("A"), (2,)),
            ST("tensor.array.expressions.array_expressions.ArraySymbol", E("B"), (3,)),
        ],
        {},
    ),
]
