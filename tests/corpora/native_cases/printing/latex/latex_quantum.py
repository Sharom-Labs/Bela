"""Quantum label constructors and adjacency, including all semantic branches."""

from _native_case_types import LT, ST, E, T

CASES = [
    ("TransformToSymPyExpr.bra", [LT(), [T("<"), E("x"), T("|")]], {}),
    ("TransformToSymPyExpr.ket", [LT(), [T("|"), E("x"), T(">")]], {}),
    (
        "TransformToSymPyExpr.inner_product",
        [LT(), [T("<"), E("x"), T("|"), E("y"), T(">")]],
        {},
    ),
    ("TransformToSymPyExpr.adjacent_expressions", [LT(), [E("x"), E("y")]], {}),
    ("TransformToSymPyExpr.adjacent_expressions", [LT(), [E("d"), E("x")]], {}),
    (
        "TransformToSymPyExpr.adjacent_expressions",
        [LT(), [(E("d"), E("x")), E("sin(x)")]],
        {},
    ),
    (
        "TransformToSymPyExpr.adjacent_expressions",
        [LT(), [ST("quantum.Ket", E("x")), ST("quantum.Bra", E("y"))]],
        {},
    ),
    ("TransformToSymPyExpr.adjacent_expressions", [LT(), [(), E("x")]], {}),
]
