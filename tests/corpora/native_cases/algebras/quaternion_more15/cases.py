"""Quaternion integration results through portable constructors."""

from _native_case_types import ST, E, T

CASES = []
for parts in [(1, 2, 3, 4), (0, 0, 0, 0), (1, 0, 0, 0), (E("x"), E("x**2"), 0, 1)]:
    q = ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *parts)
    CASES.extend(
        [
            ("Quaternion.integrate", [q, E("x")], {}),
            ("Quaternion.integrate", [q, (E("x"), 0, 1)], {}),
        ]
    )
