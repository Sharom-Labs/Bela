"""Normal lines of ellipses go through the point and are perpendicular there."""

import cmath
import math

import pytest
from sympy_bela.sympy import Rational, Symbol
from sympy_bela.sympy.geometry import Circle, Ellipse, Line, Point


def feet(a, b, u, v, samples=20000):
    """The number of parameters t where the normal at (a cos t, b sin t)
    goes through (u, v), counted by the turns of its sign."""

    def g(t):
        return (a * a - b * b) * math.sin(t) * math.cos(t) + (
            v * b * math.cos(t) - u * a * math.sin(t)
        )

    values = [g(2 * math.pi * (k + 0.123) / samples) for k in range(samples)]
    return sum(p * q < 0 for p, q in zip(values, values[1:] + values[:1]))


def check(e, p, count):
    lines = e.normal_lines(p)
    assert len(lines) == count
    a, b = float(e.hradius), float(e.vradius)
    cx, cy = map(float, e.center.args)
    u, v = float(p[0]) - cx, float(p[1]) - cy
    slopes = []
    for line in lines:
        (x1, y1), (x2, y2) = [map(float, q.args) for q in line.points]
        dx, dy = x2 - x1, y2 - y1
        size = math.hypot(dx, dy)
        dx, dy = dx / size, dy / size
        x0, y0 = x1 - cx, y1 - cy
        assert abs((u - x0) * dy - (v - y0) * dx) < 1e-7
        # Somewhere on the ellipse this line is along the normal.
        A = (dx / a) ** 2 + (dy / b) ** 2
        B = u * dx / a**2 + v * dy / b**2
        C = (u / a) ** 2 + (v / b) ** 2 - 1
        roots = [(-B + s * cmath.sqrt(B * B - A * C)).real / A for s in (1, -1)]
        off = [
            abs((u + k * dx) / a**2 * dy - (v + k * dy) / b**2 * dx) for k in roots
        ]
        assert min(off) < 1e-6
        slopes.append(math.atan2(dy, dx) % math.pi)
    slopes.sort()
    assert all(q - p > 1e-9 for p, q in zip(slopes, slopes[1:]))


@pytest.mark.parametrize("p", [(1, 1), (3, 4), (0, 1), (5, 0), (-1, 2)])
def test_a_circle_has_one_normal_line_through_a_point(p):
    check(Circle(Point(0, 0), 2), Point(p), 1)
    check(Circle(Point(1, -1), 2), Point(p) + Point(1, -1), 1)


HALF = Rational(1, 2)


@pytest.mark.parametrize(
    "p",
    [
        *[(1, 1), (2, 1), (HALF, HALF), (3, 1), (4, 5), (-HALF, Rational(1, 5))],
        *[(Rational(1, 10), Rational(-1, 10)), (0, 7), (7, 0)],
    ],
)
def test_normal_lines_of_an_ellipse(p):
    for a, b in ((3, 2), (2, 3)):
        count = feet(a, b, *map(float, p))
        if 0 in p:
            # The two feet on that axis are on one line.
            count -= 1
        check(Ellipse(Point(0, 0), a, b), Point(p), count)


@pytest.mark.parametrize("p", [(HALF, 0), (-1, 0), (0, HALF), (0, -2)])
def test_a_point_on_an_axis_near_the_center_has_three(p):
    check(Ellipse(Point(0, 0), 3, 2), Point(p), 3)
    check(Ellipse(Point(2, 1), 3, 2), Point(p) + Point(2, 1), 3)


def test_the_precision_is_that_of_the_numbers():
    exact = Ellipse(Point(0, 0), 3, 2).normal_lines((2, 1))
    for prec in (4, 20):
        rounded = Ellipse(Point(0, 0), 3, 2).normal_lines((2, 1), prec=prec)
        assert len(rounded) == len(exact)
        for a, b in zip(exact, rounded):
            for p, q in zip(a.points, b.points):
                assert max(abs(c.evalf(30)) for c in p - q) < 10 ** (2 - prec)


def test_the_center_is_on_both_axes():
    check(Ellipse(Point(1, 2), 3, 2), Point(1, 2), 2)


def test_an_undecided_number_of_lines_is_an_error():
    x = Symbol("x", positive=True)
    e = Ellipse(Point(0, 0), x, 1)
    with pytest.raises(NotImplementedError):
        e.normal_lines(Point(x + 1, 0))
    assert Circle(Point(0, 0), x).normal_lines(Point(x, 0)) == [
        Line(Point(0, 0), slope=0)
    ]
