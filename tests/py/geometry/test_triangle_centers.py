"""The circles and centers of random triangles, by independent formulas."""

import random

import pytest
from sympy_bela.sympy import Rational, Segment, simplify, sqrt
from sympy_bela.sympy.geometry import Point, Polygon, Triangle
from sympy_bela.sympy.geometry.exceptions import GeometryError


def random_triangles(count):
    rng = random.Random(20261224)
    while count:
        v = [(rng.randint(-6, 6), rng.randint(-6, 6)) for _ in range(3)]
        (ax, ay), (bx, by), (cx, cy) = v
        area2 = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
        if area2:
            count -= 1
            yield v, area2


def distance_to_line(p, a, b):
    """The numerical distance of ``p`` to the line through ``a`` and ``b``."""
    (px, py), (ax, ay), (bx, by) = [[complex(t).real for t in q] for q in (p, a, b)]
    size = ((bx - ax) ** 2 + (by - ay) ** 2) ** 0.5
    return abs((bx - ax) * (py - ay) - (by - ay) * (px - ax)) / size


@pytest.mark.parametrize("v, area2", random_triangles(12))
def test_centers_of_a_random_triangle(v, area2):
    t = Triangle(*map(Point, v))
    edges = [(v[i], v[(i + 1) % 3]) for i in range(3)]
    lengths = [((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2) ** 0.5 for a, b in edges]
    size = abs(area2)
    assert t.area == Rational(area2, 2)

    r = float(t.inradius)
    assert r == pytest.approx(size / sum(lengths))
    assert float(t.incircle.radius) == pytest.approx(r)
    for a, b in edges:
        assert distance_to_line(t.incenter.args, a, b) == pytest.approx(r)

    # The excircle at a side touches it from outside: its center and the
    # opposite vertex are on different sides of it.
    for i, (a, b) in enumerate(edges):
        side = t.sides[i]
        radius = float(t.exradii[side])
        assert radius == pytest.approx(size / (sum(lengths) - 2 * lengths[i]))
        center = t.excenters[side].args
        for c, d in edges:
            assert distance_to_line(center, c, d) == pytest.approx(radius)
        x, y = map(float, center)
        o = v[(i + 2) % 3]
        turn = [
            (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])
            for q in ((x, y), o)
        ]
        assert turn[0] * turn[1] < 0

    h = t.orthocenter
    for i in range(3):
        p, q, s = (Point(v[(i + k) % 3]) for k in range(3))
        assert (h - p).dot(s - q) == 0
    o = t.circumcenter
    assert len({simplify(o.distance(Point(p)) ** 2) for p in v}) == 1


@pytest.mark.parametrize("new", [Triangle, Polygon])
@pytest.mark.parametrize(
    "points, ends",
    [
        ([(0, 0), (3, 0), (1, 0)], [(0, 0), (3, 0)]),
        ([(0, 0), (1, 0), (-1, 0)], [(-1, 0), (1, 0)]),
        ([(1, 1), (0, 0), (3, 3)], [(0, 0), (3, 3)]),
        ([(0, 5), (0, 1), (0, 2)], [(0, 1), (0, 5)]),
    ],
)
def test_collinear_vertices_give_the_whole_segment(new, points, ends):
    segment = new(*map(Point, points))
    assert isinstance(segment, Segment)
    assert set(segment.points) == set(map(Point, ends))


def test_flat_triangles_from_sides():
    assert Triangle(sss=(1, 2, 1)).length == 2
    assert Triangle(sas=(1, 0, 2)).length == 2


@pytest.mark.parametrize(
    "asa", [(90, 1, 90), (30, 2, 150), (0, 1, 0), (0, 1, 180), (120, 1, 90)]
)
def test_angles_whose_sides_do_not_meet(asa):
    with pytest.raises(GeometryError):
        Triangle(asa=asa)


def test_a_triangle_from_two_angles():
    t = Triangle(asa=(60, sqrt(3), 60))
    assert all(simplify(s.length - sqrt(3)) == 0 for s in t.sides)
