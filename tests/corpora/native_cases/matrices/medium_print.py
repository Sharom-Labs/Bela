"""Nonzero rendering of concrete classes, symbolic entries and empty shapes."""

from _native_case_types import E, M, T

CASES = [
    ("MatrixBase.print_nonzero", [matrix, symbol], {})
    for matrix in [
        M("((0,1),(x,0))"),
        E("SparseMatrix([[0,2],[0,0]])"),
        E("ImmutableMatrix([[0,1],[2,0]])"),
        E("Matrix(0,3,[])"),
        E("Matrix(3,0,[])"),
    ]
    for symbol in [T("X"), T("ab"), T(""), 2]
]
