"""Portable axis fixtures use the shared Quaternion constructor."""

from _native_case_types import ST, E, T

CASES = [
    (
        "Quaternion.axis",
        [ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *parts)],
        {},
    )
    for parts in (
        (1, 1, 1, 1),
        (2, 0, 3, 0),
        (0, -2, 0, 0),
        (1, E("x"), E("y"), E("z")),
        (1, 0, 0, 0),
        (0, 0, 0, 0),
        (1, E("I"), 0, 0, False),
        (4, 0, 3, 0, True, 5),
    )
]
