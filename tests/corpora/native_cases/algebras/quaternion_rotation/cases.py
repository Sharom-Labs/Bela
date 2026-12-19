"""Quaternion rotation matrices with both formulas and translated origins."""

from _native_case_types import ST, E, T

CASES = [
    (
        "Quaternion.to_rotation_matrix",
        [
            ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *parts),
            point,
            homogeneous,
        ],
        {},
    )
    for parts in (
        (1, 2, 3, 4),
        (1, 0, 0, 0),
        (0, 0, 0, 0),
        (E("w"), E("x"), E("y"), E("z")),
    )
    for point in (None, [1, 2, 3])
    for homogeneous in (True, False)
]
CASES += [
    (
        "Quaternion.to_rotation_matrix",
        [
            ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), 1, 2, 3, 4),
            point,
        ],
        {},
    )
    for point in ([], 0, True, [1, 2], [1, 2, 3, 4], T("ab"), T(""))
]
