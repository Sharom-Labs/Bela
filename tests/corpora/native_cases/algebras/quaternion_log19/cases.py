"""Live 1.14 log results plus the already-approved zero/positive scalar fixes."""

from _native_case_types import ST, E, T

CASES = [
    (
        "Quaternion.log",
        [ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *parts)],
        {},
    )
    for parts in [
        (1, 2, 3, 4),
        (-1, 0, 0, 0),
        (1, 1, E("I"), 0),
        (E("w"), E("x"), E("y"), E("z")),
        (1, 0, 0, 0),
        (0, 0, 0, 0),
    ]
]
