"""Reshape evaluation of symbolic and explicit arrays/matrices."""

from _native_case_types import AV, ST, E, M


def node(name, *args):
    return ST("tensor.array.expressions.array_expressions." + name, *args)


A = node("ArraySymbol", E("A"), (6,))
values = [
    A,
    E("MatrixSymbol('M', 2, 3)"),
    M("[[1,2,3],[4,5,6]]"),
    AV("ImmutableDenseNDimArray", ("1", "2", "3", "4", "5", "6"), (2, 3)),
]
CASES = []
for value in values:
    reshaped = node("Reshape", value, (3, 2))
    for hints in (
        {},
        {"deep": True},
        {"deep": False},
        {"deep": 0},
        {"deep": True, "ignored": 1},
    ):
        CASES.append(("Reshape.doit", [reshaped], hints))
CASES.extend(
    [
        ("Reshape.doit", [node("Reshape", A, (3, 2)), 1], {"deep": False}),
        ("Reshape.doit", [node("Reshape", A, (3, 2)), 1], {}),
        ("Reshape.doit", [], {}),
    ]
)
