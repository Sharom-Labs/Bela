"""Integrals of an exponential with a pole in its exponent at a limit."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a", positive=True)


def test_an_integral_to_a_point_where_the_exponential_vanishes():
    # The antiderivative has `Ei(exp_polar(I*pi)/x)`.
    value = s.integrate(s.exp(-1 / x), (x, 0, 1))
    assert abs(s.N(value) - s.N(s.exp(-1) + s.Ei(-1))) < 1e-12


@pytest.mark.parametrize("limits", [(-1, 1), (-1, 0), (-2, 3)])
def test_an_integral_that_diverges_does_not_raise(limits):
    value = s.integrate(s.exp(-1 / x), (x, *limits))
    assert value == s.oo or value.has(s.Integral)


def test_an_integral_with_a_symbolic_limit_does_not_raise():
    value = s.integrate(s.exp(-1 / x), (x, 0, a))
    expected = s.exp(-1) + s.Ei(-1)
    assert abs(s.N(value.subs(a, 1).doit()) - s.N(expected)) < 1e-12
