"""A function of any linear argument has the antiderivative of f(a*x + b)."""

import pytest
import sympy_bela.sympy as sp

p, x = sp.symbols("p x")
R = sp.Rational
ARGUMENT = (2 * x / 3 - R(2, 5)) * (2 * p - 10)


@pytest.mark.parametrize("function", [sp.asec, sp.acosh, sp.atan, sp.erf])
def test_the_form_of_a_linear_argument_does_not_matter(function):
    a, b = sp.symbols("a b")
    f = function(ARGUMENT)
    answer = sp.integrate(f, x)
    plain = sp.integrate(function(a * x + b), x)
    assert answer.count_ops() < 3 * plain.count_ops()
    point = {p: R(17, 2), x: R(9, 4)}
    difference = (answer.diff(x) - f).subs(point)
    assert abs(sp.N(difference)) < 1e-12


@pytest.mark.parametrize("function", [sp.acosh, sp.atan, sp.erf])
def test_a_slope_of_zero_keeps_its_case(function):
    answer = sp.integrate(function(ARGUMENT), x)
    assert sp.simplify(answer.subs(p, 5) - function(0) * x) == 0


def test_an_argument_with_decimals():
    x, p = sp.symbols("x p", real=True)
    answer = sp.integrate(sp.asec((2 * x / 3 + 0.1 - 0.5) * (2 * p - 10)), x)
    assert not answer.has(sp.Integral)
