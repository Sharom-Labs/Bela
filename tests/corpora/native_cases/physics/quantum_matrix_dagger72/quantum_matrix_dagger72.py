"""Genuine dense, mutable and sparse matrices, plus source rejection cases."""

from _native_case_types import MM, SM, E, M, T

CASES = [
    ("matrix_dagger", [value], {})
    for value in (
        M("((1,I),(2+3*I,4))"),
        MM("((1,I,3),(2,4,5))"),
        SM("((0,I),(0,2))"),
        M("((1,2,3),)"),
        M("((I,),)"),
        E("x"),
        None,
        3,
        T("bad"),
    )
]
CASES += [("matrix_dagger", [], {}), ("matrix_dagger", [None, None], {})]
