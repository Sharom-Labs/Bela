"""Coordinate and region methods over checked, portable vector fixtures."""

from _native_case_types import ST, E, M, T

C = ST("vector.coordsysrect.CoordSys3D", T("C"))
I = ST("vector.vector.BaseVector", 0, C)
ZERO = ST("vector.vector.VectorZero")
ORIGIN = ST("vector.point.Point", T("C.origin"), ZERO)
P = ST("vector.point.Point", T("P"), I, ORIGIN)
D = ST("vector.coordsysrect.CoordSys3D", T("D"), None, C, I)
SPHERICAL = ST("CoordSys3D.create_new", C, T("S"), T("spherical"))
LAMBDA = ST("CoordSys3D.create_new", C, T("L"), E("Lambda((x,y,z), (x,y,z))"))
REGION = ST("vector.implicitregion.ImplicitRegion", (E("x"), E("y")), E("x**2+y**2-4"))
LINE = ST("vector.implicitregion.ImplicitRegion", (E("x"), E("y")), E("x+y-1"))

CASES = [
    ("CoordSys3D.lame_coefficients", [C], {}),
    ("CoordSys3D.lame_coefficients", [SPHERICAL], {}),
    ("CoordSys3D.base_scalars", [C], {}),
    ("CoordSys3D.base_scalars", [SPHERICAL], {}),
    ("CoordSys3D.base_vectors", [C], {}),
    ("CoordSys3D.transformation_to_parent", [D], {}),
    ("CoordSys3D.transformation_to_parent", [SPHERICAL], {}),
    ("CoordSys3D.position_wrt", [D, C], {}),
    ("CoordSys3D.position_wrt", [C, C], {}),
    ("Point.position_wrt", [P, ORIGIN], {}),
    ("Point.position_wrt", [P, C], {}),
    ("CoordSys3D.transformation_from_parent_function", [C, 1], {}),
    (
        "ImplicitRegion.rational_parametrization",
        [REGION],
        {
            "reg_point": ST(
                "_obj_slot",
                ST("CoordSys3D.transformation_from_parent_function", D),
                T("call"),
                3,
                0,
                0,
            )
        },
    ),
    (
        "ImplicitRegion.rational_parametrization",
        [REGION],
        {
            "reg_point": ST(
                "_obj_slot",
                ST(
                    "CoordSys3D.transformation_from_parent_function",
                    ST("CoordSys3D.create_new", C, T("K"), T("cartesian")),
                ),
                T("call"),
                2,
                0,
                0,
            )
        },
    ),
    ("CoordSys3D.orient_new", [C, T("A"), []], {}),
    ("CoordSys3D.orient_new", [C, T("A"), []], {"location": I}),
    (
        "CoordSys3D.orient_new",
        [C, T("A"), []],
        {"vector_names": (T("u"), T("v"), T("w"))},
    ),
    ("CoordSys3D.rotation_matrix", [C, D], {}),
    ("CoordSys3D.rotation_matrix", [C, C], {}),
    (
        "AxisOrienter.rotation_matrix",
        [ST("vector.orienters.AxisOrienter", E("pi/2"), I), C],
        {},
    ),
    ("CoordSys3D.create_new", [C, T("S"), T("spherical")], {}),
    (
        "CoordSys3D.create_new",
        [C, T("D"), ST("sympify", (M("((1,0,0),(0,1,0),(0,0,1))"), I))],
        {},
    ),
    (
        "CoordSys3D.create_new",
        [C, T("S"), T("cartesian")],
        {"variable_names": (T("a"), T("b"), T("c"))},
    ),
    (
        "CoordSys3D.create_new",
        [C, T("S"), T("cartesian")],
        {"vector_names": (T("a"), T("b"))},
    ),
    ("CoordSys3D.transformation_from_parent", [D], {}),
    ("CoordSys3D.transformation_from_parent", [SPHERICAL], {}),
    ("parametric_region_list", [REGION], {}),
    ("parametric_region_list", [REGION, (T("u"), T("v"))], {}),
    ("parametric_region_list", [E("Circle(Point(0,0), 2)")], {"parameter": E("u")}),
    ("parametric_region_list", [LINE], {}),
    ("parametric_region_list", [E("Point(1,2)")], {}),
    ("parametric_region_list", [E("Circle(Point(0,0), 2)")], {}),
    ("ImplicitRegion.rational_parametrization", [REGION], {}),
    ("ImplicitRegion.rational_parametrization", [REGION], {"parameters": E("t")}),
    (
        "ImplicitRegion.rational_parametrization",
        [REGION],
        {"parameters": (T("u"), T("v"))},
    ),
    ("ImplicitRegion.rational_parametrization", [REGION], {"reg_point": (2, 0)}),
    ("ImplicitRegion.rational_parametrization", [LINE], {}),
]
