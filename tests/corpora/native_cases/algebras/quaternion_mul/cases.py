"""Portable scalar and quaternion multiplication, including cached norms."""

from _native_case_types import ST, E, T

Q = "sympy.algebras.quaternion.Quaternion"

CASES = [
    ("Quaternion.mul", [ST("_obj_construct", T(Q), *parts), other], {})
    for parts, other in (
        ((1, 2, 3, 4), ST("_obj_construct", T(Q), 5, 6, 7, 8)),
        ((1, 2, 3, 4), 2),
        ((1, 2, 3, 4), E("Symbol('x',real=True)")),
        ((1, 2, 3, 4), E("x")),
        ((1, 2, 3, 4), E("I")),
        ((1, 2, 3, 4), E("2+3*I")),
        ((1, 2, 3, 4), E("Symbol('n',commutative=False)")),
        ((1, 2, 3, 4), T("2")),
        ((1, 2, 3, 4), None),
        ((1, 2, 3, 4), True),
        ((4, 0, 3, 0, True, 5), 2),
        ((4, 0, 3, 0, False, 5), E("x")),
        ((4, 0, 3, 0, True, 5), ST("_obj_construct", T(Q), 0, 0, 0, 2)),
        ((1, 2, 3, 4), ST("_obj_construct", T(Q), 4, 0, 3, 0, True, 5)),
        ((E("3+4*I"), E("2+5*I"), 0, E("7+8*I"), False), E("2+3*I")),
    )
]

CASES += [
    ("Quaternion._generic_mul", [left, right], {})
    for left, right in (
        (2, 3),
        (T("a"), 2),
        (ST("_obj_construct", T(Q), 1, 2, 3, 4), E("2")),
        (E("2"), ST("_obj_construct", T(Q), 1, 2, 3, 4)),
        (2, ST("_obj_construct", T(Q), 1, 2, 3, 4)),
        (ST("_obj_construct", T(Q), 1, 2, 3, 4), 2),
        (E("x"), E("y")),
    )
]
