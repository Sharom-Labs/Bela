"""Augmented-assignment dispatch, validation and operator-key errors."""

from _native_case_types import E, T

CASES = [
    ("aug_assign", [E("x"), T(operator), E("y + 1")], {})
    for operator in ("+", "-", "*", "/", "%")
]
CASES += [
    (
        "aug_assign",
        [E("x"), T(operator) if isinstance(operator, str) else operator, 2],
        {},
    )
    for operator in ("**", "+=", "", None, 1, True, [], {})
]
CASES += [
    ("aug_assign", [1, T("+"), 2], {}),
    ("aug_assign", [E("x + y"), T("-"), 1], {}),
    ("aug_assign", [E("x"), T("+"), E("MatrixSymbol('A', 2, 2)")], {}),
    (
        "aug_assign",
        [E("MatrixSymbol('A', 2, 2)"), T("+"), E("MatrixSymbol('B', 2, 2)")],
        {},
    ),
    ("aug_assign", [], {"lhs": E("x"), "op": T("+"), "rhs": 1}),
]
