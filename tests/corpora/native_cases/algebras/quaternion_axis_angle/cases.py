"""Axis normalization, exact rotation components and source failures."""

from _native_case_types import C, E, T

CASES = [
    ("Quaternion.from_axis_angle", [C("Quaternion"), vector, angle], {})
    for vector, angle in (
        ((1, 0, 0), E("pi")),
        ((0, 1, 0), E("pi/2")),
        ((1, 2, 3), 0),
        ((E("sqrt(3)/3"), E("sqrt(3)/3"), E("sqrt(3)/3")), E("2*pi/3")),
        ((E("x"), E("y"), E("z")), E("t")),
        ((0, 0, 0), E("pi")),
        ((True, False, False), E("pi")),
        ((1, 2, 3), E("I")),
        ((), 0),
        ((1, 2), 0),
        ((1, 2, 3, 4), 0),
        (1, 0),
        ((T("a"), 0, 0), 0),
    )
]
