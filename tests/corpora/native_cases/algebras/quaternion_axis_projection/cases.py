"""Quaternion axis extraction, including signs and supplied norms."""

from _native_case_types import ST, E

CASES = [
    (
        "Quaternion.to_axis_angle",
        [ST("_obj_construct", "sympy.algebras.quaternion.Quaternion", *values)],
        {},
    )
    for values in [
        (1, 1, 1, 1),
        (1, 1, 1, 1, True, 2),
        (1.0, 1.0, 1.0, 1.0),
        (-1, 1, 1, 1),
        (0, 1, 0, 0),
        (0, 0, 1, 0),
        (0, 0, 0, 1),
        (1, 2, 3, 4),
        (-1, -2, -3, -4),
        (1, 0, 0, 0),
        (0, 0, 0, 0),
        (E("sqrt(2)/2"), E("sqrt(2)/2"), 0, 0),
    ]
]
