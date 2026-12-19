"""Portable normalization fixtures use the shared Quaternion constructor."""

from _native_case_types import ST, E, T

CASES = [
    (
        "Quaternion.normalize",
        [ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *parts)],
        {},
    )
    for parts in (
        (1, 2, 3, 4),
        (0, 0, 0, 0),
        (1, 0, 0, 0),
        (0, 1, 0, 0),
        (1, 2, 2, 0),
        (E("I"), 0, 0, 0),
        (0, E("I"), 0, 0),
        (E("w"), E("x"), E("y"), E("z")),
    )
]
