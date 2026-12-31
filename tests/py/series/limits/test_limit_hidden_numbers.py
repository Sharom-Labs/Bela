"""Limits that need the sign of a number that is 0 or has none."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a", positive=True)


@pytest.mark.parametrize("base", [2, 3, 5])
def test_an_exponent_that_is_zero_without_being_written_so(base):
    # The exponents of `f` and of its other form differ by
    # `1 - log((b*sqrt(b))**(2/(3*log(b))))`, which is 0.
    f = s.sqrt(base) ** (3 * x)
    assert s.limit(f / (1 + f), x, s.oo) == 1
    g = s.sqrt(base) ** (-3 / x)
    assert s.limit(g / (1 + g), x, 0, "-") == 1
    assert s.limit(g / (1 + g), x, 0, "+") == 0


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
