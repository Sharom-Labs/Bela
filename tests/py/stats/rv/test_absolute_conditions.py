"""Probabilities of events that bound a function of two variables twice."""

import pytest
from sympy_bela.sympy import Abs, Max, Rational, simplify
from sympy_bela.sympy.stats import Normal, P, Uniform

half = Rational(1, 2)
X, Y = Uniform("X", 0, 1), Uniform("Y", 0, 1)


@pytest.mark.parametrize(
    "event, expected",
    [
        (Abs(X - Y) > half, Rational(1, 4)),
        (Abs(X - Y) >= half, Rational(1, 4)),
        (Abs(X - Y) < half, Rational(3, 4)),
        (half < Abs(X - Y), Rational(1, 4)),
        (Abs(X + Y - 1) < half, Rational(3, 4)),
        (Abs(X - Y) > 2, 0),
        (Abs(X - Y) > -1, 1),
        (Abs(X - Y) < -1, 0),
        ((X - Y) ** 2 > Rational(1, 4), Rational(1, 4)),
        ((X - Y > half) | (Y - X > half), Rational(1, 4)),
        ((X - Y > Rational(1, 4)) & (X - Y < half), Rational(5, 32)),
        (Max(X, Y) > half, Rational(3, 4)),
        (Abs(X) < half, half),
        (Abs(X - half) > Rational(1, 4), half),
    ],
)
def test_two_uniform_variables(event, expected):
    assert simplify(P(event) - expected) == 0


def test_an_event_on_the_distance_of_other_variables():
    u, v = Normal("u", 0, 1), Normal("v", 0, 1)
    # u - v is normal with variance 2: erfc(1/2)
    assert abs(P(Abs(u - v) > 1).evalf() - 0.4795001221869535) < 1e-9
    assert abs(P(Abs(u) < 1).evalf() - 0.6826894921370859) < 1e-9
