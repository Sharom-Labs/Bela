"""Portable quaternion powers, fixed-norm inverses and conjugates."""

from _native_case_types import ST, E, T

Q = "sympy.algebras.quaternion.Quaternion"
CASES = [
    ("Quaternion.pow", [ST("_obj_construct", T(Q), 1, 2, 3, 4), exponent], {})
    for exponent in [
        0,
        1,
        2,
        3,
        4,
        -1,
        -2,
        E("Rational(1,2)"),
        2.0,
        T("2"),
        True,
        None,
        E("x"),
    ]
]
CASES += [
    (operation, [ST("_obj_construct", T(Q), *parts)], {})
    for operation in ["Quaternion.inverse", "Quaternion._eval_conjugate"]
    for parts in [
        (0, 0, 0, 0),
        (1, 2, 3, 4),
        (4, 0, 3, 0, True, 5),
        (E("1+I"), 2, 0, 0, False),
    ]
]

CASES += [
    ("Quaternion.pow", [ST("_obj_construct", T(Q), 4, 0, 3, 0, True, 5), exponent], {})
    for exponent in [1, 2, -1]
]
