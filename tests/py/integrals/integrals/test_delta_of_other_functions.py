"""The mass of a delta at every point where its argument is zero."""

import pytest
from sympy_bela.sympy import (
    Abs,
    DiracDelta,
    Heaviside,
    Integral,
    Max,
    Rational,
    Symbol,
    expand,
    integrate,
    symbols,
)

x = Symbol("x")
b, y = symbols("b y", real=True)


@pytest.mark.parametrize(
    "argument, lower, upper, expected",
    [
        (Abs(x) - Rational(1, 2), -1, 1, 2),
        (Abs(x) - Rational(1, 2), 0, 1, 1),
        (Abs(x - 1) - Rational(1, 2), 0, 1, 1),
        (2 * Abs(x) - 1, -1, 1, 1),
        (Max(x, 2) - 3, 0, 5, 1),
        (x**2 - Rational(1, 4), 0, 1, 1),
    ],
)
def test_delta_of_an_absolute_value(argument, lower, upper, expected):
    assert integrate(DiracDelta(argument), (x, lower, upper)) == expected


def test_delta_with_a_scale_of_unknown_sign():
    answer = integrate(DiracDelta(x * y - b), (x, 0, 1))
    for scale, shift, expected in [(2, 1, 0.5), (-2, -1, 0.5), (2, 3, 0), (-2, 1, 0)]:
        assert abs(answer.subs({y: scale, b: shift}).evalf() - expected) < 1e-12


def test_delta_whose_zeros_are_not_known_is_kept():
    p = Symbol("p", positive=True)
    f = DiracDelta(x**5 - x - p)
    assert expand(f, diracdelta=True, wrt=x) == f
    assert integrate(f, (x, 0, 5)).has(Integral)
    assert integrate(f, x).has(Integral)
    # The quadratic has both.
    assert integrate(DiracDelta(x**2 - 1), x).has(Heaviside)
