"""Existing #30141 exponential target through portable Quaternion construction."""

from _native_case_types import ST, E, T

CASES = [
    (
        "Quaternion.exp",
        [ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *parts)],
        {},
    )
    for parts in [
        (1, 2, 3, 4),
        (0, 1, 0, 0),
        (E("w"), E("x"), E("y"), E("z")),
        (0, 0, 0, 0),
    ]
]
