"""Explicit powers: all selectors, scalar exponents, classes and failures."""

from _native_case_types import MM, E, M, T

CASES = [
    ("MatrixBase.pow", [matrix, exponent], {"method": method})
    for matrix in [M("((2,0),(0,3))"), M("((1,1),(0,1))"), MM("((1,1),(0,1))")]
    for exponent in [0, 1, 3, -2, E("Rational(1,2)"), E("Float(2)"), E("n")]
    for method in [None, T("multiply"), T("mulsimp"), T("jordan"), T("cayley")]
]
CASES += [
    ("MatrixBase.pow", [matrix, exponent], {})
    for matrix in [
        E("ImmutableMatrix([[1,1],[0,1]])"),
        E("SparseMatrix([[0,1],[0,0]])"),
        E("ImmutableSparseMatrix([[0,1],[0,0]])"),
        E("Matrix([])"),
        M("((1,2,3),(4,5,6))"),
    ]
    for exponent in [0, 1, 2, E("n")]
]
CASES += [
    ("MatrixBase.pow", [M("((1,1),(0,1))"), 2], {"method": method})
    for method in [T("invalid"), T(""), 1, [], {}]
]
CASES += [("MatrixBase.pow", [M("((1,1),(0,1))"), T("x")], {})]
CASES += [
    ("MatrixBase.pow", [M("((1,1),(0,1))"), exponent], {"method": method})
    for exponent in [E("Float(-2)"), -100001]
    for method in [None, T("jordan")]
]
