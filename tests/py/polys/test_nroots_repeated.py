"""Numerical roots of polynomials with repeated roots."""

import pytest
from sympy_bela.sympy import I, Poly, Rational, nroots, pi, sqrt, symbols

x = symbols("x")


@pytest.mark.parametrize(
    "p, roots",
    [
        (x**7, [0] * 7),
        ((x - 1) ** 7, [1] * 7),
        ((x**2 - 2) ** 2, [-sqrt(2)] * 2 + [sqrt(2)] * 2),
        (x**3 * (x - 1) ** 2, [0, 0, 0, 1, 1]),
        ((x**2 + 1) ** 3, [-I] * 3 + [I] * 3),
        ((x**2 - 2) ** 4 * (x - 3), [-sqrt(2)] * 4 + [sqrt(2)] * 4 + [3]),
        ((3 * x - 1) ** 5 * (x**2 + x + 1) ** 2, [Rational(1, 3)] * 5 + [-Rational(1, 2) - sqrt(3) * I / 2] * 2 + [-Rational(1, 2) + sqrt(3) * I / 2] * 2),
        # Coefficients that aren't rational.
        ((x - 1) ** 2 * (x - sqrt(2)), [1, 1, sqrt(2)]),
        ((x - sqrt(2)) ** 3 * (x + 1), [-1] + [sqrt(2)] * 3),
        ((x - pi) ** 2 * (x + 1), [-1, pi, pi]),
        ((x - I) ** 4, [I] * 4),
        (Poly(x**5 * (x - 0.5), x), [0] * 5 + [Rational(1, 2)]),
        (Poly(x**5 * (x - I), x), [0] * 5 + [I]),
    ],
    ids=str,
)
@pytest.mark.parametrize("digits", [15, 40])
def test_repeated_roots(p, roots, digits):
    found = nroots(p, n=digits)
    assert len(found) == len(roots)
    if digits == 40 and p.has(0.5):
        digits = 15
    for one, other in zip(found, roots):
        assert abs((one - other).evalf(digits)) < 10 ** (2 - digits)
