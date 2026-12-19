"""Quaternion and scalar addition with live fields and constructor defaults."""

from _native_case_types import ST, E, T

CASES = [
    (
        "Quaternion.add",
        [
            ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *parts),
            other,
        ],
        {},
    )
    for parts in ((1, 2, 3, 4), (1, 2, 3, 4, False), (1, 2, 2, 0, True, 3))
    for other in (
        2,
        E("I"),
        E("2+3*I"),
        E("x"),
        ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), 4, 3, 2, 1),
    )
]
CASES += [
    (
        "Quaternion.add",
        [
            ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), 1, 2, 3, 4),
            other,
        ],
        {},
    )
    for other in (T("x+1"), None, [1, 2])
]
