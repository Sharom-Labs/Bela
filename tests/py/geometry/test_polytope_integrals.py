"""Integrals over polytopes: only of polynomials, and right for all of them."""

import random

import pytest
from sympy_bela.sympy import Rational, integrate, sin, sqrt, symbols
from sympy_bela.sympy.geometry import Point, Triangle
from sympy_bela.sympy.integrals.intpoly import polytope_integrate
from sympy_bela.sympy.polys.polyerrors import PolynomialError

x, y, z = symbols("x y z")
TRIANGLE = Triangle(Point(0, 0), Point(1, 2), Point(3, 1))


def over_triangle(f):
    """The integral over TRIANGLE by its map from the unit triangle."""
    s, t = symbols("s t")
    g = f.subs({x: s + 3 * t, y: 2 * s + t}, simultaneous=True)
    return 5 * integrate(g.expand(), (t, 0, 1 - s), (s, 0, 1))


@pytest.mark.parametrize("f", [1 / x, x**-2, sqrt(x), sin(x), x**y, x / y])
def test_integrands_that_are_no_polynomials(f):
    with pytest.raises(PolynomialError):
        polytope_integrate(TRIANGLE, f)


def test_mixed_degrees_and_factored_polynomials():
    rng = random.Random(7)
    cases = [(x + 1) ** 2, x * (x + 1), (x + y) * (x - 2) + 3]
    for _ in range(8):
        cases.append(
            sum(rng.randint(-4, 4) * x**i * y**j for i in range(3) for j in range(3))
            + Rational(1, 3)
        )
    # A clockwise boundary only turns the sign.
    sign = polytope_integrate(TRIANGLE, 1) / over_triangle(x**0)
    assert abs(sign) == 1
    for f in cases:
        assert polytope_integrate(TRIANGLE, f) == sign * over_triangle(f), f


CUBE = [
    [(0, 0, 0), (0, 0, 2), (0, 2, 0), (0, 2, 2), (2, 0, 0), (2, 0, 2), (2, 2, 0)]
    + [(2, 2, 2)],
    *[[2, 6, 7, 3], [3, 7, 5, 1], [7, 6, 4, 5], [1, 5, 4, 0], [3, 1, 0, 2]],
    [0, 4, 6, 2],
]


@pytest.mark.parametrize("f", [x + 1, (x + 1) ** 2, x * (y + z) + 2, x**2 * y - z])
def test_mixed_degrees_over_a_cube(f):
    expected = integrate(f.expand(), (x, 0, 2), (y, 0, 2), (z, 0, 2))
    # The faces of CUBE are listed clockwise from outside.
    assert polytope_integrate(CUBE, 1) == -8
    assert polytope_integrate(CUBE, f) == -expected
