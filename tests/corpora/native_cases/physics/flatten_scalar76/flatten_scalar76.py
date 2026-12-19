"""Canonical scalar, dense, shared-mutable and sparse input domains."""

from _native_case_types import MM, SM, E, M, T

CASES = [
    ("flatten_scalar", [value], {})
    for value in (
        M("((3,),)"),
        M("((I,),)"),
        MM("((x,),)"),
        SM("((0,),)"),
        M("((1,2),(3,4))"),
        MM("((1,2),)"),
        SM("((0,0),(0,2))"),
        E("x"),
        3,
        None,
        T("raw"),
        [1, 2],
    )
]
CASES += [
    ("flatten_scalar", [], {}),
    ("flatten_scalar", [None, None], {}),
    ("flatten_scalar", [None], {"unexpected": True}),
]
