"""Regular polygons: exact transforms, containment and invalid arguments."""

from _native_case_types import E

SQUARE = E("RegularPolygon(Point(0, 0), 2, 4)")
SHIFTED = E("RegularPolygon(Point(1, 2), 3, 5, pi/7)")
CASES = [
    ("RegularPolygon.encloses_point", [SQUARE, E("Point(0,0)")], {}),
    ("RegularPolygon.encloses_point", [SQUARE, E("Point(2,0)")], {}),
    ("RegularPolygon.encloses_point", [SQUARE, E("Point(3,0)")], {}),
    ("RegularPolygon.encloses_point", [SQUARE, [0, 0]], {}),
    ("RegularPolygon.encloses_point", [SQUARE, E("Point(x,y)")], {}),
    ("RegularPolygon.rotate", [SQUARE, E("pi/2")], {}),
    ("RegularPolygon.rotate", [SHIFTED], {"angle": E("pi/3"), "pt": E("Point(2,1)")}),
    ("RegularPolygon.rotate", [SHIFTED, 0], {}),
    ("RegularPolygon.rotate", [SHIFTED, E("pi/2"), [1, 2]], {}),
    ("RegularPolygon.scale", [SQUARE], {}),
    ("RegularPolygon.scale", [SQUARE, 2, 2], {}),
    ("RegularPolygon.scale", [SQUARE, 2, 3], {}),
    ("RegularPolygon.scale", [SHIFTED], {"x": 2, "y": 2, "pt": E("Point(1,1)")}),
    ("RegularPolygon.scale", [SQUARE, -1, -1], {}),
    ("RegularPolygon.scale", [SQUARE, 0, 1], {}),
    ("RegularPolygon.reflect", [SQUARE, E("Line(Point(0,0),Point(1,0))")], {}),
    ("RegularPolygon.reflect", [SHIFTED, E("Line(Point(1,0),Point(0,1))")], {}),
    ("RegularPolygon.reflect", [SHIFTED, E("Point(0,0)")], {}),
    ("RegularPolygon.reflect", [SQUARE, 2], {}),
    ("RegularPolygon.reflect", [SQUARE, None], {}),
    (
        "RegularPolygon.reflect",
        [SQUARE, E("Line3D(Point3D(0,0,0),Point3D(1,1,1))")],
        {},
    ),
]
