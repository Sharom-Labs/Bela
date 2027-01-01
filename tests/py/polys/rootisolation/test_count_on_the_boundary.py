"""Roots on the edge of a rectangle count with their multiplicity, as those
inside do; the expected counts are read off the factors."""

import pytest
from sympy_bela.sympy import I, Poly, symbols

x = symbols("x")


@pytest.mark.parametrize(
    "f, low, high, count",
    [
        ((x + 1) ** 2 * (x - 5), -1 - I, 1 + I, 2),
        (x * (x + 1) ** 3, -1 - I, 1 + I, 4),
        (x**4, -1 - I, 1 + I, 4),
        ((x**2 + 1) ** 2 * (x - 3), -2 - I, 2 + I, 4),
        # Segments: no inside, both ends belong to them.
        (x**2 + 1, -I, I, 2),
        (x**2 + 1, -I, 2 * I, 2),
        (x**2 + 1, -I / 2, 2 * I, 1),
        ((x**2 + 1) ** 3 * x, -I, I, 7),
        (x**2 + 1, 1 - I, 1 + I, 0),
        (x**2 - 2 * x + 2, I, 2 + I, 1),
    ],
)
def test_count_roots(f, low, high, count):
    assert Poly(f, x).count_roots(low, high) == count
