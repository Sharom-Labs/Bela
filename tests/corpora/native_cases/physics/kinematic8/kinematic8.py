"""All Euler tables and quaternion equations, using portable scalar expressions."""

from _native_case_types import E, T

CASES = [
    (
        "kinematic_equations",
        [
            [E("u1"), E("u2"), E("u3")],
            [E("q1(t)"), E("q2(t)"), E("q3(t)")],
            T(kind),
            T(order),
        ],
        {},
    )
    for kind in ("body", "space")
    for order in (
        "123",
        "231",
        "312",
        "132",
        "213",
        "321",
        "121",
        "131",
        "212",
        "232",
        "313",
        "323",
        "",
        "1",
        "xyz",
    )
]
CASES += [
    (
        "kinematic_equations",
        [
            [E("u1"), E("u2"), E("u3")],
            [E("e0(t)"), E("e1(t)"), E("e2(t)"), E("e3(t)")],
            T("quaternion"),
        ],
        {},
    )
]
CASES += [
    (
        "kinematic_equations",
        [[0, 0, 0], [E("q1"), E("q2"), E("q3")], T("body"), T("123")],
        {},
    )
]
