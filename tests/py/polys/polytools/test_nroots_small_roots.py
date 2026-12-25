"""Digits of roots much smaller (or larger) than 1 are relative to them."""

import pytest
from sympy_bela.sympy import Float, I, Poly, Rational, nroots, sqrt, symbols, sympify

x = symbols("x")
E = Rational(1, 10)


def close(found, roots, digits):
    left = [sympify(s) for s in roots]
    assert len(found) == len(left)
    for r in found:
        best = min(left, key=lambda s: abs((r - s).evalf(60)))
        assert abs((r - best).evalf(60)) <= abs(best.evalf(60)) * E ** (digits - 1)
        left.remove(best)


@pytest.mark.parametrize(
    "roots",
    [
        [E**20, -(E**20)],
        [0, E**40],
        [E**30, 2 * E**30],
        [E**20, 1, 10**20],
        [E**200, -3, 5 * E**7],
        [I * E**20, -I * E**20],
        [E**25 * (1 + I), E**25 * (1 - I), 3],
        [10**30 * I, -(10**30) * I],
    ],
)
@pytest.mark.parametrize("digits", [5, 15, 30])
def test_known_roots(roots, digits):
    p = Poly(1, x)
    for r in roots:
        p = p * Poly(x - r, x, extension=I)
    p = Poly(p.as_expr().expand(), x)
    close(p.nroots(n=digits), roots, digits)


def test_cube_roots_of_a_small_number():
    r = E**20
    turned = [r * (-1 + s * sqrt(3) * I) / 2 for s in (1, -1)]
    close(nroots(x**3 - E**60, n=5), [r, *turned], 5)


def test_eject_needs_a_generator_that_stays():
    y = symbols("y")
    with pytest.raises(NotImplementedError):
        Poly(x**2, x).eject(x)
    with pytest.raises(NotImplementedError):
        Poly(x * y, x, y).eject(x, y)
    assert Poly(x * y, x, y).eject(y) == Poly(y * x, x, domain="ZZ[y]")


def test_a_root_with_a_huge_exponent():
    tiny = Float("0.5", 15) ** (10**20)
    small, large = Poly((x - tiny) * (x - 2), x).nroots()
    assert abs(large - 2) < 1e-12
    assert abs(small / tiny - 1) < 1e-12
