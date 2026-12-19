"""Integrals with Heaviside and DiracDelta factors."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
H = s.Heaviside
D = s.DiracDelta


# The Meijer G form of these has `x` as a polar variable, so for x < 0 it
# took the wrong side of the step.
@pytest.mark.parametrize("a", [-2, -1, 1, 2])
@pytest.mark.parametrize("g", [s.S.One, x, x**2, s.exp(x)])
def test_step_primitive_on_both_sides(a, g):
    lo, hi = -3, 4
    over = s.integrate(g, (x, a, hi))
    assert s.simplify(s.integrate(H(x - a) * g, (x, lo, hi)) - over) == 0
    under = s.integrate(g, (x, lo, a))
    assert s.simplify(s.integrate(H(a - x) * g, (x, lo, hi)) - under) == 0


@pytest.mark.parametrize("a", [-1, 1])
def test_step_primitive_is_constant_left_of_the_step(a):
    f = s.integrate(H(x - a) * x, x)
    assert f.subs(x, a - 2) == f.subs(x, a - 1)
    assert f.subs(x, 3) - f.subs(x, a - 1) == s.Rational(9 - a**2, 2)


# Half the weight at an end, in step with Heaviside(0) = 1/2.
@pytest.mark.parametrize(
    "f, lo, hi, value",
    [
        (D(x), 0, 1, s.S.Half),
        (D(x), -1, 0, s.S.Half),
        (D(x), 0, s.oo, s.S.Half),
        (D(x), -1, 1, 1),
        (D(x), 1, 2, 0),
        (D(x - 1), 0, 1, s.S.Half),
        (D(x - 1) * x, 0, 1, s.S.Half),
        (D(x) * s.cos(x), 0, 1, s.S.Half),
        (D(x) * s.cos(x), 0, s.oo, s.S.Half),
    ],
)
def test_delta_at_an_end(f, lo, hi, value):
    assert s.integrate(f, (x, lo, hi)) == value
