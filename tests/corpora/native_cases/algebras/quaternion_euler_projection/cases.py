"""Euler extraction across all axis sequences, flags and singularities."""

from _native_case_types import ST, E, T

SEQUENCES = [
    "xyz",
    "xzy",
    "yxz",
    "yzx",
    "zxy",
    "zyx",
    "xyx",
    "xzx",
    "yxy",
    "yzy",
    "zxz",
    "zyz",
]
CASES = [
    (
        "Quaternion.to_euler",
        [
            ST("_obj_construct", "sympy.algebras.quaternion.Quaternion", 1, 2, 3, 4),
            T(sequence),
        ],
        {"angle_addition": addition, "avoid_square_root": avoid},
    )
    for sequence in [*SEQUENCES, *(sequence.upper() for sequence in SEQUENCES)]
    for addition, avoid in [(True, False), (False, False), (True, True), (False, True)]
]
CASES += [
    (
        "Quaternion.to_euler",
        [
            ST("_obj_construct", "sympy.algebras.quaternion.Quaternion", *values),
            T(sequence),
        ],
        {"avoid_square_root": avoid},
    )
    for values, sequence in [
        ((1, 0, 0, 0), "zyz"),
        ((1, 0, 0, 0), "ZYZ"),
        ((0, 1, 0, 0), "zyz"),
        ((0, 1, 0, 0), "ZYZ"),
        ((0, 0, 1, 0), "xyx"),
        ((0, 0, 1, 0), "XYX"),
        ((1, 0, 1, 0), "xyz"),
        ((1, 0, 1, 0), "XYZ"),
        ((1, 2, 2, 0, True, 3), "xyz"),
        ((1.0, 2.0, 3.0, 4.0), "xyz"),
        ((E("a"), E("b"), E("c"), E("d")), "zyz"),
    ]
    for avoid in [False, True]
]
CASES += [
    (
        "Quaternion.to_euler",
        [
            ST("_obj_construct", "sympy.algebras.quaternion.Quaternion", *values),
            sequence,
        ],
        {},
    )
    for values, sequence in [
        ((0, 0, 0, 0), T("xyz")),
        ((0, 0, 0, 0), None),
        ((1, 2, 3, 4), None),
        ((1, 2, 3, 4), T("xxz")),
        ((1, 2, 3, 4), T("xy")),
        ((1, 2, 3, 4), T("xYz")),
    ]
]
