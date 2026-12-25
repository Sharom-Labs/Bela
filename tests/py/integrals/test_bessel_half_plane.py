"""Antiderivatives of K and Y hold for a negative argument, or stay open."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")


@pytest.mark.parametrize("keywords", [{}, {"meijerg": True}])
@pytest.mark.parametrize(
    "f",
    [
        x * s.besselk(0, x),
        x**2 * s.besselk(0, x),
        x * s.besselk(1, x),
        x * s.besselk(0, 2 * x),
        x**2 * s.bessely(1, x),
    ],
)
def test_derivative_for_negative_argument(f, keywords):
    primitive = s.integrate(f, x, **keywords)
    if primitive.has(s.Integral):
        return
    assert not primitive.has(s.meijerg)
    slope = primitive.diff(x) - f
    for v in (s.Rational(3, 2), -s.Rational(3, 2), -1 + s.I / 2):
        assert abs(complex(slope.subs(x, v).n())) < 1e-10


def test_nonnegative_argument_keeps_the_closed_form():
    p = s.Symbol("p", positive=True)
    assert not s.integrate(p**2 * s.besselk(0, p), p).has(s.Integral)
