"""Actual Point constructors and source graph errors; connected graphs in C test."""

from _native_case_types import ST, T


def point(name):
    return ST("_obj_construct", T("sympy.physics.vector.point.Point"), T(name))


CASES = [
    ("Point.pos_from", [point("A"), point("B")], {}),
    ("Point.pos_from", [point("same"), point("same")], {}),
    ("Point.pos_from", [None, point("B")], {}),
    ("Point.pos_from", [], {}),
    ("Point.pos_from", [point("A"), point("B")], {"bad": True}),
]
