"""Geometry engine-backed method and function reference cases."""

from _native_case_types import E, T

CASES = [
    (
        "geometry.intersection",
        [E("Line(Point(0,0),Point(2,0))"), E("Line(Point(0,0),Point(0,2))")],
        {},
    ),
    (
        "GeometryEntity.encloses",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))"), E("Point(0,0)")],
        {},
    ),
    (
        "Plane.angle_between",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Plane(Point3D(0,0,0),normal_vector=(0,1,0))"),
        ],
        {},
    ),
    (
        "Plane.projection",
        [E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"), E("Point3D(1,1,1)")],
        {},
    ),
    (
        "Plane.intersection",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Plane(Point3D(0,0,0),normal_vector=(0,1,0))"),
        ],
        {},
    ),
    (
        "GeometryEntity.equals",
        [
            E("Polygon(Point(0,0),Point(2,0),Point(0,2))"),
            E("Polygon(Point(0,0),Point(2,0),Point(0,2))"),
        ],
        {},
    ),
    ("geometry.idiff", [E("x**2+y**2-1"), E("y"), E("x")], {}),
    ("geometry.idiff", [E("x**2+y**2-1"), E("y"), E("x")], {"n": 2}),
    (
        "Circle.intersection",
        [E("Circle(Point(0,0),2)"), E("Line(Point(0,0),Point(2,0))")],
        {},
    ),
    (
        "Plane.equals",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
        ],
        {},
    ),
    (
        "Parabola.intersection",
        [
            E("Parabola(Point(0,1),Line(Point(0,0),Point(1,0)))"),
            E("Line(Point(0,0),Point(2,0))"),
        ],
        {},
    ),
    (
        "Polygon.intersection",
        [
            E("Polygon(Point(0,0),Point(2,0),Point(0,2))"),
            E("Line(Point(0,0),Point(2,0))"),
        ],
        {},
    ),
    (
        "Polygon.distance",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))"), E("Point(3,3)")],
        {},
    ),
    (
        "Plane.distance",
        [E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"), E("Point3D(1,1,1)")],
        {},
    ),
    ("Line3D.equation", [E("Line3D(Point3D(0,0,0),Point3D(1,2,3))")], {}),
    (
        "Plane.perpendicular_plane",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Point3D(0,0,0)"),
            E("Point3D(1,0,0)"),
        ],
        {},
    ),
    ("Circle.scale", [E("Circle(Point(0,0),2)")], {}),
    ("Curve.rotate", [E("Curve((t,t**2),(t,0,1))")], {}),
    (
        "Polygon.encloses_point",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))"), E("Point(1/2,1/2)")],
        {},
    ),
    ("geometry.centroid", [E("Point(0,0)"), E("Point(2,0)"), E("Point(0,2)")], {}),
    ("geometry.convex_hull", [E("Point(0,0)"), E("Point(2,0)"), E("Point(0,2)")], {}),
    ("Curve.arbitrary_point", [E("Curve((t,t**2),(t,0,1))")], {}),
    ("Polygon.arbitrary_point", [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("GeometryEntity.scale", [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")], {}),
    (
        "GeometryEntity.rotate",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))"), E("pi/2")],
        {},
    ),
    ("Ellipse.section_modulus", [E("Ellipse(Point(0,0),2,1)")], {}),
    (
        "GeometryEntity.reflect",
        [
            E("Polygon(Point(0,0),Point(2,0),Point(0,2))"),
            E("Line(Point(0,0),Point(2,0))"),
        ],
        {},
    ),
    ("GeometryEntity.translate", [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")], {}),
    (
        "Polygon.first_moment_of_area",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")],
        {},
    ),
    ("Polygon.section_modulus", [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("Triangle.is_equilateral", [E("Triangle(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("Plane.arbitrary_point", [E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))")], {}),
    (
        "GeometryEntity.parameter_value",
        [E("Line(Point(0,0),Point(2,0))"), E("Point(2,0)"), E("t")],
        {},
    ),
    ("Curve.translate", [E("Curve((t,t**2),(t,0,1))")], {}),
    (
        "Plane.is_perpendicular",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Plane(Point3D(0,0,0),normal_vector=(0,1,0))"),
        ],
        {},
    ),
    (
        "Polygon.cut_section",
        [
            E("Polygon(Point(0,0),Point(2,0),Point(0,2))"),
            E("Line(Point(0,0),Point(2,0))"),
        ],
        {},
    ),
    ("Polygon.is_convex", [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")], {}),
    (
        "Polygon.second_moment_of_area",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")],
        {},
    ),
    (
        "geometry.are_coplanar",
        [E("Point3D(0,0,0)"), E("Point3D(1,1,1)"), E("Point3D(1,0,0)")],
        {},
    ),
    (
        "geometry.farthest_points",
        [E("Point(0,0)"), E("Point(2,0)"), E("Point(0,2)")],
        {},
    ),
    (
        "Plane.parameter_value",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Point3D(0,0,0)"),
            E("u"),
            E("v"),
        ],
        {},
    ),
    (
        "Polygon.parameter_value",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))"), E("Point(0,0)"), E("t")],
        {},
    ),
    (
        "Circle.reflect",
        [E("Circle(Point(0,0),2)"), E("Line(Point(0,0),Point(2,0))")],
        {},
    ),
    (
        "Plane.projection_line",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Line3D(Point3D(0,0,1),Point3D(1,0,1))"),
        ],
        {},
    ),
    ("Curve.scale", [E("Curve((t,t**2),(t,0,1))")], {}),
    ("Ellipse.polar_second_moment_of_area", [E("Ellipse(Point(0,0),2,1)")], {}),
    (
        "Polygon.polar_second_moment_of_area",
        [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")],
        {},
    ),
    ("Circle.equation", [E("Circle(Point(0,0),2)")], {}),
    (
        "Plane.are_concurrent",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Plane(Point3D(0,0,0),normal_vector=(0,1,0))"),
        ],
        {},
    ),
    (
        "Plane.is_coplanar",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
        ],
        {},
    ),
    (
        "geometry.are_similar",
        [
            E("Triangle(Point(0,0),Point(2,0),Point(0,2))"),
            E("Triangle(Point(0,0),Point(2,0),Point(0,2))"),
        ],
        {},
    ),
    ("Parabola.equation", [E("Parabola(Point(0,1),Line(Point(0,0),Point(1,0)))")], {}),
    ("Plane.equation", [E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))")], {}),
    ("Curve.plot_interval", [E("Curve((t,t**2),(t,0,1))")], {}),
    ("Polygon.bisectors", [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("Triangle.bisectors", [E("Triangle(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("Triangle.is_isosceles", [E("Triangle(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("Triangle.is_right", [E("Triangle(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("Triangle.is_scalene", [E("Triangle(Point(0,0),Point(2,0),Point(0,2))")], {}),
    (
        "Plane.is_parallel",
        [
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
            E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"),
        ],
        {},
    ),
    ("geometry.translate", [1, 2], {}),
    (
        "Triangle.is_similar",
        [
            E("Triangle(Point(0,0),Point(2,0),Point(0,2))"),
            E("Triangle(Point(0,0),Point(2,0),Point(0,2))"),
        ],
        {},
    ),
    (
        "geometry.closest_points",
        [E("Point(0,0)"), E("Point(2,0)"), E("Point(0,2)")],
        {},
    ),
    ("geometry.find", [T("x"), E("x+y")], {}),
    (
        "Plane.perpendicular_line",
        [E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"), E("Point3D(0,0,0)")],
        {},
    ),
    ("Polygon.plot_interval", [E("Polygon(Point(0,0),Point(2,0),Point(0,2))")], {}),
    ("geometry.rotate", [E("pi/2")], {}),
    ("geometry.scale", [2, 3], {}),
    (
        "Plane.parallel_plane",
        [E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))"), E("Point3D(1,1,1)")],
        {},
    ),
    ("geometry.rad", [180], {}),
    ("geometry.rad", [], {"d": 1.25}),
    ("geometry.rad", [180], {"d": 90}),
    ("geometry.deg", [E("pi")], {}),
]
