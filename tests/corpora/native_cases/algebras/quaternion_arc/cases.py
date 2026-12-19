"""Portable rotation-arc comparisons and source zero-quaternion rejection."""

from _native_case_types import ST, E, T

CASES = [
    (
        "Quaternion.arc_coplanar",
        [
            ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *q)
            for q in pair
        ],
        {},
    )
    for pair in (
        ((1, 4, 4, 4), (3, 8, 8, 8)),
        ((2, 8, 13, 12), (3, 8, 8, 8)),
        ((1, 4, 4, 4), (3, -8, -8, -8)),
        ((1, 0, 0, 0), (3, 8, 8, 8)),
        ((0, 0, 0, 0), (3, 8, 8, 8)),
        ((3, 8, 8, 8), (0, 0, 0, 0)),
        ((1, E("x"), 0, 0), (2, E("y"), 0, 0)),
        ((1, E("x"), E("y"), E("z")), (2, 1, 1, 1)),
        ((1, 1, E("I"), 0, False), (2, 1, E("I"), 0, False)),
    )
]
