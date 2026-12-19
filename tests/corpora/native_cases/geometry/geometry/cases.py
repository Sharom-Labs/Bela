"""Geometry descriptor cases, checked against live SymPy 1.14."""

from _native_case_types import E, K, M

P = E("Point(1, 2)")
Q = E("Point(3, 4)")
O = E("Point(0, 0)")
P3 = E("Point3D(1, 2, 3)")
Q3 = E("Point3D(3, 4, 5)")
L = E("Line(Point(0, 0), Point(1, 0))")
V = E("Line(Point(0, 0), Point(0, 1))")
RAY = E("Ray(Point(0, 0), Point(2, 0))")
SEG = E("Segment(Point(0, 0), Point(2, 0))")
ELL = E("Ellipse(Point(0, 0), 5, 3)")

CASES = [
    ("Point.affine_rank", [K("Point"), O, P, Q], {}),
    ("Point.affine_rank", [K("Point")], {}),
    ("Point.are_coplanar", [K("Point"), P3, Q3, E("Point3D(0, 0, 0)")], {}),
    ("Point.project", [K("Point"), P, Q], {}),
    ("Point.is_collinear", [O, P, Q], {}),
    ("Point.is_concyclic", [O, P, Q], {}),
    ("Point.intersection", [P, P], {}),
    ("Point2D.rotate", [P, E("pi/2")], {}),
    ("Point2D.rotate", [P, E("pi/2"), O], {}),
    ("Point2D.scale", [P], {"x": 2, "y": 3}),
    ("Point2D.translate", [P], {"x": -1, "y": 2}),
    ("Point2D.transform", [P, M("((1,0,0),(0,1,0),(2,3,1))")], {}),
    ("Point3D.are_collinear", [K("Point3D"), P3, Q3, E("Point3D(5, 6, 7)")], {}),
    ("Point3D.intersection", [P3, P3], {}),
    ("Point3D.scale", [P3], {"x": 2, "y": 3, "z": 4}),
    ("Point3D.translate", [P3], {"x": 1, "y": -1, "z": 2}),
    ("Point3D.transform", [P3, M("((1,0,0,0),(0,1,0,0),(0,0,1,0),(2,3,4,1))")], {}),
    ("LinearEntity.arbitrary_point", [L], {}),
    (
        "LinearEntity.are_concurrent",
        [K("Line"), L, V, E("Line(Point(0,0),Point(1,1))")],
        {},
    ),
    ("LinearEntity.contains", [L, O], {}),
    ("LinearEntity.intersection", [L, V], {}),
    ("LinearEntity.projection", [L, P], {}),
    ("Line.contains", [L, O], {}),
    ("Line.distance", [L, P], {}),
    ("Line.equals", [L, L], {}),
    ("Line.plot_interval", [L], {}),
    ("Ray.contains", [RAY, O], {}),
    ("Ray.distance", [RAY, P], {}),
    ("Ray.equals", [RAY, RAY], {}),
    ("Ray.plot_interval", [RAY], {}),
    ("Segment.contains", [SEG, O], {}),
    ("Segment.equals", [SEG, SEG], {}),
    ("Segment.distance", [SEG, P], {}),
    ("Segment.perpendicular_bisector", [SEG], {}),
    ("Segment.perpendicular_bisector", [SEG, E("Point(1,2)")], {}),
    ("Segment.plot_interval", [SEG], {}),
    ("LinearEntity2D.perpendicular_line", [L, P], {}),
    ("Line2D.equation", [L], {}),
    ("Ray2D.closing_angle", [RAY, E("Ray(Point(0,0),Point(0,1))")], {}),
    ("Line3D.distance", [E("Line3D(Point3D(0,0,0),Point3D(1,0,0))"), P3], {}),
    ("Ellipse.arbitrary_point", [ELL], {}),
    ("Ellipse.encloses_point", [ELL, O], {}),
    ("Ellipse.equation", [ELL], {}),
    ("Ellipse.evolute", [ELL], {}),
    ("Ellipse.intersection", [ELL, L], {}),
    ("Ellipse.is_tangent", [ELL, E("Line(Point(5,0),Point(5,1))")], {}),
    ("Ellipse.normal_lines", [ELL, O], {}),
    ("Ellipse.auxiliary_circle", [ELL], {}),
    ("Ellipse.director_circle", [ELL], {}),
    ("Ellipse.plot_interval", [ELL], {}),
    ("Ellipse.reflect", [ELL, L], {}),
    ("Ellipse.rotate", [ELL, E("pi/2")], {}),
    ("Ellipse.scale", [ELL, 2, 3], {}),
    ("Ellipse.tangent_lines", [ELL, E("Point(5,0)")], {}),
    ("Ellipse.second_moment_of_area", [ELL], {}),
    ("LinearEntity.bisectors", [L, E("Line(Point(0,1),Point(1,1))")], {}),
    # Real geometry exceptions, not just binder errors.
    ("Point.dot", [P, E("Point3D(1,2,3)")], {}),
    ("Point2D.transform", [P, M("((1,0),(0,1))")], {}),
]

for method in (
    "distance",
    "dot",
    "equals",
    "is_scalar_multiple",
    "midpoint",
    "taxicab_distance",
    "canberra_distance",
):
    CASES.append((f"Point.{method}", [P, Q], {}))
for method in ("direction_cosine", "direction_ratio"):
    CASES.append((f"Point3D.{method}", [P3, Q3], {}))
for method in (
    "angle_between",
    "smallest_angle_between",
    "is_parallel",
    "is_perpendicular",
    "is_similar",
    "bisectors",
):
    CASES.append((f"LinearEntity.{method}", [L, V], {}))
for method in ("parallel_line", "perpendicular_line", "perpendicular_segment"):
    CASES.append((f"LinearEntity.{method}", [L, P], {}))
