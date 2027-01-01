"""Products of an exponential, a polynomial, and an error function."""

import pytest
import sympy_bela.sympy as sympy
from sympy_bela.sympy import Integral, Piecewise, Rational, cos, erf, erfc, erfi, exp

a, b, c, d, x = sympy.symbols("a b c d x")


def test_plain_answers():
    quarter = Rational(1, 4)
    half = Rational(1, 2)
    f = sympy.integrate(exp(x) * erf(x), x)
    assert f == exp(x) * erf(x) - exp(quarter) * erf(x - half)
    f = sympy.integrate(exp(x) * erfi(x), x)
    assert f == exp(x) * erfi(x) - exp(-quarter) * erfi(x + half)
    f = sympy.integrate(exp(x) * erf(x) + cos(x), x)
    assert f == exp(x) * erf(x) - exp(quarter) * erf(x - half) + sympy.sin(x)


@pytest.mark.parametrize("function", [erf, erfc, erfi])
@pytest.mark.parametrize("power", [0, 1, 2])
@pytest.mark.parametrize(
    "values",
    [
        {a: Rational(1, 2), b: 1, c: Rational(-3, 2), d: 2},
        {a: 1 + sympy.I, b: sympy.I, c: 2 - sympy.I, d: sympy.I / 3},
        {a: 0, b: 1, c: 2, d: 1},
        {a: 1, b: 0, c: 0, d: 1},
        {a: 0, b: 1, c: 0, d: 1},
    ],
)
def test_the_derivative_for_each_case(function, power, values):
    f = x**power * exp(a * x + b) * function(c * x + d)
    answer = sympy.integrate(f, x)
    assert not answer.has(Integral)
    difference = answer.subs(values).diff(x) - f.subs(values)
    assert abs(sympy.N(difference.subs(x, Rational(7, 10)), 30)) < 1e-20


def test_definite_integrals():
    value = sympy.integrate(exp(x) * erf(x), (x, 0, 1))
    assert abs(sympy.N(value) - 0.954028107313607) < 1e-12
    value = sympy.integrate(exp(-x) * erf(x), (x, 0, sympy.oo))
    assert value == exp(Rational(1, 4)) * erfc(Rational(1, 2))


def test_numbers_have_no_cases():
    assert not sympy.integrate(exp(2 * x + 1) * erf(x + 3), x).has(Piecewise)
