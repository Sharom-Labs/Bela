"""Reversed limits of a `Piecewise` with conditions on parameters alone."""

import pytest
from sympy_bela.sympy import Min, Piecewise, Rational, integrate, symbols

r, s, x = symbols("r s x", real=True)
MIN = Min(r, s, x)
CASES = Piecewise((1, r < s), (x, x < s), (2, True))


@pytest.mark.parametrize(
    ("f", "limits", "at", "value"),
    [
        # minus the integral of -2 from 1 to 2
        (MIN, (2, 1), {r: -2, s: -1}, 2),
        # minus the integral of x from 1 to 2
        (MIN, (2, 1), {r: 5, s: 6}, Rational(-3, 2)),
        (CASES, (2, 1), {r: 0, s: 1}, -1),
        (CASES, (2, 1), {r: 1, s: 0}, -2),
        # x from 1 to 3/2 is 5/8, and 2 from 3/2 to 2 is 1
        (CASES, (2, 1), {r: 2, s: Rational(3, 2)}, Rational(-13, 8)),
        # min(1, 2, x) is 1 from 1 to 2
        (MIN, (2 * r, r), {r: 1, s: 2}, -1),
        (MIN, (r, 2 * r), {r: 1, s: 2}, 1),
    ],
)
def test_value(f, limits, at, value):
    assert integrate(f, (x, *limits)).subs(at) == value
