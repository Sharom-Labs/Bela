"""Symbolic-array explicit evaluation reaches C through shared operations."""
from _native_case_types import AV, ST


def node(name, *args):
    return ST("tensor.array.expressions.array_expressions." + name, *args)


a = AV("ImmutableDenseNDimArray", ("1", "2", "3", "4"), (2, 2))
b = AV("ImmutableDenseNDimArray", ("5", "6"), (2,))
CASES = [
    ("ArrayTensorProduct.as_explicit", [node("ArrayTensorProduct", a, b)], {}),
    ("ArrayAdd.as_explicit", [node("ArrayAdd", a, a)], {}),
    ("PermuteDims.as_explicit", [node("PermuteDims", a, [1, 0])], {}),
    ("ArrayContraction.as_explicit", [node("ArrayContraction", a, (0, 1))], {}),
    ("ArrayDiagonal.as_explicit", [node("ArrayDiagonal", a, (0, 1))], {}),
    ("Reshape.as_explicit", [node("Reshape", a, (4,))], {}),
]
