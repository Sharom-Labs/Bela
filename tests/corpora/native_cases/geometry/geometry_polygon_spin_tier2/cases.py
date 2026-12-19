"""In-place rotation uses real owned regular-polygon receivers in C."""

from _native_case_types import ST, E, T


def polygon(rotation=0):
    return ST(
        "_obj_construct",
        T("sympy.geometry.polygon.RegularPolygon"),
        E("Point2D(0, 0)"),
        E("2"),
        E("5"),
        rotation,
    )


CASES = [
    ("RegularPolygon.spin", [polygon(), E("pi/6")], {}),
    ("RegularPolygon.spin", [polygon(E("pi/3")), E("-pi/2")], {}),
    ("RegularPolygon.spin", [polygon(), 0], {}),
    ("RegularPolygon.spin", [polygon(), E("x")], {}),
    ("RegularPolygon.spin", [polygon(), E("4*pi")], {}),
    ("RegularPolygon.spin", [polygon(), None], {}),
    ("RegularPolygon.spin", [polygon(), T("not an angle")], {}),
]
