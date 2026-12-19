"""The functions of ``sympy.geometry.util`` and the entities as sets and as
printed against SymPy: ``intersection``, ``convex_hull``, the closest and
farthest points, ``centroid``, ``are_coplanar``, ``are_similar``,
``idiff``, ``Union``/``Intersection`` with entities, the printers,
``GeometryEntity`` itself and the transformation matrices."""

import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from geometry_compare import run

L1 = "Line((0, 0), (1, 1))"
SQ = "Polygon((0, 0), (1, 0), (1, 1), (0, 1))"
CASES = [
    # util
    "intersection(Point(0, 0))",
    "intersection(Point(0, 0), 3)",
    f"intersection({L1}, Line((0, 1), (1, 0)), Circle((0, 0), 1))",
    "intersection(Ray((0.001, -1), (0.0008, -1.7)), Ellipse((0, 0), 4.0, 2.0), pairwise=True)",
    "convex_hull((1, -1), (1, -2), (3, -1), (-5, -2), (15, -4))",
    "convex_hull((1, -1), (1, -2), (3, -1), (-5, -2), (15, -4), polygon=False)",
    "convex_hull((0, 0), (1, 1), (2, 2))",
    "convex_hull(Point(0, 0))",
    "convex_hull(Segment((0, 0), (1, 1)), Point(1, 0))",
    "convex_hull(Point(0, 0), 3)",
    "convex_hull((0, 0, 0), (1, 1, 1), (1, 0, 1))",
    "closest_points((0, 0), (3, 0), (1, 1))",
    "closest_points(Point2D(0, 0), Point2D(1, 0), Point2D(S.Half, sqrt(3)/2))",
    "closest_points((0, 0), (0, 0))",
    "closest_points((k, 1), (k + 3, 2), (k + 2, 2))",
    "farthest_points((1, 1), (1, 2), (3, 1), (-5, 2), (15, 4))",
    "farthest_points((1, 1), (0, 0))",
    "farthest_points((1, 1))",
    "farthest_points((k, 1), (k + 3, 2), (k + 2, 2))",
    "centroid(Point(0, 0), Point(2, 0))",
    "centroid(Segment((0, 0), (2, 0)), Segment((0, 0), (2, 2)))",
    f"centroid({SQ}, Polygon((0, 0), (10, 0), (10, 10)))",
    "centroid()",
    "are_coplanar(Point3D(1, 2, 0), Point3D(1, 2, 3), Point3D(1, 3, 0))",
    "are_coplanar(Line3D((5, 0, 0), (1, -1, 1)), Line3D((0, -2, 0), (3, 1, 1)))",
    "are_coplanar(Plane((0, 0, 0), (0, 0, 1)), Point3D(1, 2, 0))",
    "are_coplanar(Line3D((5, 0, 0), (1, -1, 1)), Line((0, 3), (1, 5)))",
    f"are_similar({L1}, Line((2, 2), (3, 3)))",
    "are_similar(Triangle((0, 0), (1, 0), (0, 1)), Triangle((0, 0), (2, 0), (0, 2)))",
    "are_similar(Circle((0, 0), 1), Circle((0, 0), 2))",
    "idiff(x**2 + y**2 - 4, y, x)",
    "idiff(x**2 + y**2 - 4, y, x, 3)",
    "idiff(x + t + y, [y, t], x)",
    "idiff(Function('f')(x) * exp(Function('f')(x)) - x * exp(x), Function('f')(x), x)",
    "idiff(x**2 + y**2 - 4, 1, x)",
    "rad(90)",
    "deg(pi/3)",
    "_asa(120, 8, 52)",
    "_sss(3, 4, 5)",
    "_sas(1, 90, 1)",
    "find('x', x**2 + a)",
    "find('z', x**2 + a)",
    # sets
    # (Which of two coincident lines SymPy keeps depends on the iteration
    # order of a Python set, so only the line is compared.)
    f"Union({L1}, Line((1/2, 1/2), (5, 5))).equals({L1})",
    f"Intersection({L1}, Line((1/2, 1/2), (5, 5))).equals({L1})",
    f"Intersection({L1}, Line((5, 1), (0, 1)))",
    f"Intersection(Union({L1}, Line((5, 1), (0, 1))), Line((1, 0), (5, 1)))",
    f"Intersection({L1}, FiniteSet(Point(7, -7)))",
    f"Intersection({L1}, FiniteSet(Point(0, 0)))",
    f"Union({L1}, FiniteSet(Point(0, 0)))",
    f"Union({SQ}, FiniteSet(Point(0, 0), Point(3, 5)))",
    f"Intersection({SQ}, Polygon((0, 0), (1, 0), (3, 2)))",
    "Intersection(Circle((0, 0), 3), Line((0, 0), (1, 0)))",
    f"{L1}.contains(Point(2, 2))",
    f"{L1}.is_empty",
    f"{L1}.is_finite_set",
    f"{L1}.kind",
    "Point(1, 2).kind",
    # printing and identity
    f"str({SQ})",
    f"repr({SQ})",
    f"latex({SQ})",
    "pretty(Circle((0, 0), 1))",
    "srepr(Plane((0, 0, 0), (1, 1, 1)))",
    "str(Curve((t, 2), (t, 0, 1)))",
    f"{SQ}.__cmp__({SQ})",
    f"{SQ}.__cmp__(Point(0, 0))",
    "Point(0, 0).__cmp__(Circle((0, 0), 1))",
    "Point(1, 2).is_number",
    # simplify leaves an entity's coordinates (but not their functions)
    "simplify(Point(sin(x)**2 + cos(x)**2, sin(2*x - x)))",
    "simplify(Segment((sin(x)**2 + cos(x)**2, 0), (0, 1)))",
    "simplify(Plane((sin(x)**2 + cos(x)**2, 1, 1), (1, 1, 1)))",
    "count_ops(Point(x + 1, sin(x)))",
    "count_ops(Segment((x + 1, 0), (1, x*2)))",
    "count_ops(Plane((x, 1, 1), (1, 1, x + 1)))",
    "Circle((0, a), 1).free_symbols",
    "sorted([Point(2, 1), Point(1, 2), Point(1, 1)], key=default_sort_key)",
    "type(Point(1, 2)).__mro__[1:3]",
    "GeometryEntity(x, y)",
    "GeometryEntity(x, y) in GeometryEntity(x, y)",
    "Point(0, 0) in GeometryEntity(x, y)",
    "GeometryEntity(x, y).equals(GeometryEntity(x, y))",
    "GeometryEntity.encloses(Circle((0, 0), 5), Point(0, 0))",
    "Circle((a, b), 1)._repr_svg_()",
    "Circle((0, 0), oo)._repr_svg_()",
    "scale_m(1, 2, (3, 4)).tolist()",
    "translate_m(1, 2)",
    "rotate_m(pi/3)",
]


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "src",
    [
        "Point(1, 2)",
        "Point(1, 2, 3, 4)",
        "Segment((0, 0), (1, 2))",
        "Ray((0, 0, 0), (1, 2, 3))",
        "Circle((0, 0), 3)",
        "Ellipse((0, 0), 3, 1)",
        "Polygon((0, 0), (1, 0), (1, 1), (0, 1))",
        "RegularPolygon((0, 0), 1, 5)",
        "Triangle((0, 0), (1, 0), (0, 1))",
        "Plane((0, 0, 0), (1, 1, 1))",
        "Curve((t, 2), (t, 0, 1))",
        "Parabola((1, 1), Line((0, 0), (1, 0)))",
    ],
)
def test_pickle_round_trip(src):
    from geometry_compare import namespace

    g = eval(src, namespace(sympy_bela))
    assert pickle.loads(pickle.dumps(g)) == g
