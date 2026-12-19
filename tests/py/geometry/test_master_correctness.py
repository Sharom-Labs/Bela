"""Correctness adoptions from SymPy 33ba4758383a (not a 1.15 retarget).

Original changed assertions are all retained, including the rest of each mixed
function. Live 1.14 outcomes are asserted separately from literal master values.
"""

import itertools
import random

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy import Rational, Symbol, sqrt, symbols
from sympy_bela.sympy.geometry import (
    Circle,
    Ellipse,
    Line,
    Plane,
    Point,
    Point3D,
    Polygon,
    Ray,
    Ray3D,
    RegularPolygon,
    Segment,
    Segment3D,
    Triangle,
    centroid,
)
from sympy_bela.sympy.geometry.exceptions import GeometryError

raises = pytest.raises


def test_subs():
    # Original geometry/tests/test_entity.py::test_subs, #29044.
    x = Symbol("x", real=True)
    y = Symbol("y", real=True)
    p = Point(x, 2)
    q = Point(1, 1)
    r = Point(3, 4)
    for o in [
        p,
        Segment(p, q),
        Ray(p, q),
        Line(p, q),
        Triangle(p, q, r),
        RegularPolygon(p, 3, 6),
        Polygon(p, q, r, Point(5, 4)),
        Circle(p, 3),
        Ellipse(p, 3, 4),
    ]:
        assert "y" in str(o.subs(x, y))
    assert p.subs({x: 1}) == Point(1, 2)
    assert Point(1, 2).subs(Point(1, 2), Point(3, 4)) == Point(3, 4)
    assert Circle(Point(0, 0), 5).subs(Point(0, 0), Point(1, 1)) == Circle(
        Point(1, 1), 5
    )
    assert Line(Point(0, 0), Point(1, 0)).subs(Point(0, 0), Point(1, 1)) == Line(
        Point(1, 1), Point(1, 0)
    )
    assert Point3D(0, 0, 0).subs(Point3D(0, 0, 0), Point3D(1, 1, 1)) == Point3D(1, 1, 1)
    assert Plane(Point3D(0, 0, 0), (0, 0, 1)).subs(
        Point3D(0, 0, 0), Point3D(1, 1, 1)
    ) == Plane(Point3D(1, 1, 1), (0, 0, 1))
    assert Point(1, 2).subs((1, 2), Point(3, 4)) == Point(3, 4)
    assert Point(1, 2).subs(Point(1, 2), Point(3, 4)) == Point(3, 4)
    assert Point(1, 2).subs({(1, 2)}) == Point(2, 2)
    raises(ValueError, lambda: Point(1, 2).subs(1))
    raises(TypeError, lambda: Point(1, 1).subs((Point(1, 1), Point(1, 2)), 1, 2))


def test_validation_for_linear_entity_methods():
    # All eight original assertions, #29032. Intended error is TypeError,
    # not the ValueError suggested by the initial audit description.
    p1, p2 = Point(0, 0), Point(1, 1)
    l1 = Line(p1, p2)
    for method in (
        "is_parallel",
        "is_perpendicular",
        "angle_between",
        "smallest_angle_between",
    ):
        for args in ((p1, l1), (l1, p1)):
            with raises(TypeError, match="^Must pass only LinearEntity objects$"):
                getattr(Line, method)(*args)


def test_dimension_normalization():
    # Full original function, #28613.
    a = Plane(Point3D(1, 1, 2), normal_vector=(1, 1, 1))
    b = Point(1, 1)
    assert a.projection(b) == Point(Rational(5, 3), Rational(5, 3), Rational(2, 3))
    a, b = Point(0, 0), Point3D(0, 1)
    p = Plane(a, normal_vector=(0, 0, 1))
    assert p.perpendicular_plane(a, b) == Plane(Point3D(0, 0, 0), (1, 0, 0))
    assert Plane((1, 2, 1), (2, 1, 0), (3, 1, 2)).intersection((2, 1)) == [
        Point(2, 1, 0)
    ]
    p = Plane(Point3D(0, 0, 0), normal_vector=(10**-7, 0, 1))
    proj = p.projection(Point3D(1, 0, 0))
    assert proj in p
    assert isinstance(proj, Point3D)
    assert (
        str(proj)
        == "Point3D(100000000000000/100000000000001, 0, -10000000/100000000000001)"
    )


def test_plane_distance_parallel_segment_ray():
    # Full original function, #30779 (later symbolic-form #30827 not adopted).
    p = Plane((0, 0, 0), normal_vector=(0, 0, 1))
    s1 = Segment3D((0, 0, 1), (1, 0, 1))
    r1 = Ray3D((0, 0, 1), (1, 0, 1))
    assert p.distance(s1) == 1
    assert p.distance(r1) == 1
    assert p.distance(Ray3D((0, 0, 1), (0, 0, 2))) == 1
    assert p.distance(Segment3D((0, 0, 0), (2, 3, 0))) == 0
    assert p.distance(Ray3D((0, 0, 0), (2, 3, 0))) == 0
    p2 = Plane((1, 1, 1), normal_vector=(1, 1, 0))
    s2 = Segment3D((3, 0, 0), (4, -1, 1))
    assert p2.distance(s2) == p2.distance(Point3D(3, 0, 0))
    h = symbols("h", positive=True)
    assert p.distance(Segment3D((0, 0, h), (1, 0, h))) == h
    assert p.distance(Ray3D((0, 0, h), (1, 0, h))) == h


def test_centroid():
    # Full original geometry/tests/test_util.py::test_centroid, #29077.
    p = Polygon((0, 0), (10, 0), (10, 10))
    q = p.translate(0, 20)
    assert centroid(p, q) == Point(20, 40) / 3
    p = Segment((0, 0), (2, 0))
    q = Segment((0, 0), (2, 2))
    assert centroid(p, q) == Point(1, -sqrt(2) + 2)
    assert centroid(Point(0, 0), Point(2, 0)) == Point(2, 0) / 2
    assert centroid(Point(0, 0), Point(0, 0), Point(2, 0)) == Point(2, 0) / 3
    assert centroid(Point(0, 0), Segment((0, 0), (1, 1))) is None


def test_plane_equation_symbol_clash():
    # Full original test, #29172: capture would give 0, not a plane equation.
    x, y, z, u, v, w = symbols("x y z u v w")
    p = Plane(Point3D(x, y, z), normal_vector=(u, v, w))
    with raises(
        ValueError,
        match="^Provided symbols clash with symbols used to define the plane$",
    ):
        p.equation(x, y, z)


def test_centroid_zero_area():
    # Full original test, #29088: the signed-area centroid is undefined.
    p = Polygon((0, 2), (2, 2), (0, 0), (2, 0))
    with raises(
        GeometryError, match="^Centroid is undefined for a polygon with zero area[.]$"
    ):
        _ = p.centroid


def test_original_114_outcomes_and_literal_master_values():
    assert (
        str(Line(Point(0, 0), Point(1, 0)).subs(Point(0, 0), Point(1, 1)))
        == "Line2D(Point2D(1, 1), Point2D(1, 0))"
    )
    assert (
        str(Plane(Point3D(0, 0, 0), (0, 0, 1)).subs(Point3D(0, 0, 0), Point3D(1, 1, 1)))
        == "Plane(Point3D(1, 1, 1), (0, 0, 1))"
    )
    assert (
        str(Circle(Point(0, 0), 5).subs(Point(0, 0), Point(1, 1)))
        == "Circle(Point2D(1, 1), 5)"
    )
    for kind in ("Segment3D", "Ray3D"):
        assert (
            str(
                Plane((0, 0, 0), normal_vector=(0, 0, 1)).distance(
                    getattr(S, kind)((0, 0, 1), (1, 0, 1))
                )
            )
            == "1"
        )
    assert centroid(Point(0, 0), Segment((0, 0), (1, 1))) is None


def test_projection_exact_rational_identities():
    rng = random.Random(28613)
    for _ in range(30):
        n = Point3D(*(rng.randint(-5, 5) for _ in range(3)))
        if n == Point3D(0, 0, 0):
            continue
        origin = Point3D(*(rng.randint(-4, 4) for _ in range(3)))
        a = Point3D(*(rng.randint(-4, 4) for _ in range(3)))
        p = Plane(origin, normal_vector=n)
        q = p.projection(a)
        assert q in p
        assert p.projection(q) == q
        delta = a - q
        assert all(
            delta[i] * n[j] - delta[j] * n[i] == 0
            for i, j in itertools.combinations(range(3), 2)
        )
        for scale in (Rational(1, 10**12), -(10**12)):
            assert Plane(origin, normal_vector=n * scale).projection(a) == q
    p = Plane((0, 0, 0), normal_vector=(1, 10**10, 1))
    assert p.projection(Point3D(1, 1, 1)) in p


def test_substitution_is_structural_and_does_not_replace_coordinates():
    for dim in (2, 3, 4):
        p, q = Point(*([0] * dim)), Point(*([1] * dim))
        assert p.subs(p, q) == q
        assert p.subs(q, p) == p
    for x, y in itertools.product(range(-2, 3), repeat=2):
        p, q = Point(x, y), Point(x + 1, y - 1)
        c = Circle(p, 5)
        assert c.subs(p, q) == Circle(q, 5)
        assert c.subs(tuple(p), q) == Circle(q, 5)
        assert c.subs(p, tuple(q)) == Circle(q, 5)
        assert c.subs(q, p) == c


def test_parallel_and_nonparallel_distance_identities():
    p = Plane((0, 0, 0), normal_vector=(0, 0, 1))
    for a, b in itertools.product(range(-3, 4), repeat=2):
        segment = Segment3D((0, 0, a), (1, 0, b))
        ray = Ray3D((0, 0, a), (1, 0, b))
        expected_segment = 0 if a * b <= 0 else min(abs(a), abs(b))
        expected_ray = 0 if a * (b - a) < 0 else abs(a)
        assert p.distance(segment) == expected_segment
        assert p.distance(ray) == expected_ray


def test_mixed_centroid_types_and_zero_area_transformations():
    point, segment = Point(0, 0), Segment((0, 0), (1, 1))
    polygon = Polygon((0, 0), (1, 0), (1, 1))
    for a, b in itertools.permutations((point, segment, polygon), 2):
        assert centroid(a, b) is None
    assert centroid() is None
    for scale in (1, -2, 3):
        p = Polygon(
            *[
                (scale * x + 5, scale * y - 3)
                for x, y in ((0, 2), (2, 2), (0, 0), (2, 0))
            ]
        )
        with raises(GeometryError, match="Centroid is undefined"):
            _ = p.centroid


def test_unbound_linear_validation_all_argument_types():
    line = Line((0, 0), (1, 1))
    for method in (
        "is_parallel",
        "is_perpendicular",
        "angle_between",
        "smallest_angle_between",
    ):
        for bad in (
            None,
            1,
            (0, 0),
            Point(0, 0),
            Circle((0, 0), 2),
            Plane((0, 0, 0), (0, 0, 1)),
        ):
            for a, b in ((line, bad), (bad, line), (bad, bad)):
                with raises(TypeError, match="^Must pass only LinearEntity objects$"):
                    getattr(Line, method)(a, b)


def test_plane_equation_parameter_capture_and_fresh_coordinates():
    x, y, z, a, b, c = symbols("x y z a b c", real=True)
    p = Plane((x, y, z), normal_vector=(1, 2, 3))
    assert p.equation(a, b, c) == a + 2 * b + 3 * c - x - 2 * y - 3 * z
    for coords in ((x, b, c), (a, y, c), (a, b, z)):
        with raises(ValueError, match="Provided symbols clash"):
            p.equation(*coords)
    # Omitted coordinates retain 1.14's default-symbol behavior.
    assert p.equation() == 0
