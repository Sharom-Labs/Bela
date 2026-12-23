"""Integrands with Floats are integrated with exact numbers in their place."""

import pytest
from integral_answers import is_antiderivative
from sympy_bela import sympy

x, a = sympy.symbols("x a")
UNDEFINED = (sympy.nan, sympy.zoo, sympy.oo)


@pytest.mark.parametrize(
    "integrand",
    [
        "x*tan(1.3*x)",
        "x*cot(1.3*x)",
        "x*tanh(1.3*x)",
        "x*sec(1.3*x)",
        "x*sec(1.3*x)**2",
        "x/(1 + exp(1.3*x))",
        "1/(cos(x) + 2.5)",
        "x**2.0*exp(0.5*x)",
        "log(a + 3.1*x)/x",
        # Once answered with 0, `log(x)`, and one of three logarithms.
        "1/(x**4 + 3.1)",
        "(x**2 + 0.45)/(x**3 + 4.7*x)",
        "1/(x**3 + 3.1)",
    ],
)
def test_decimal_coefficients(integrand):
    f = sympy.sympify(integrand, locals={"x": x, "a": a})
    answer = sympy.integrate(f, x)
    assert not answer.has(sympy.Integral, *UNDEFINED)
    assert answer.has(sympy.Float)
    assert is_antiderivative(f, x, answer)


def test_exact_exponents_stay_exact():
    answer = sympy.integrate(1.3 * x**2 * sympy.sqrt(x), x)
    assert {p.exp for p in answer.atoms(sympy.Pow)} == {sympy.Rational(7, 2)}
    answer = sympy.integrate(x**1.5 * sympy.log(x), x)
    assert {p.exp for p in answer.atoms(sympy.Pow)} == {sympy.Float(2.5)}


def test_precision_is_kept():
    f = x * sympy.tan(sympy.Float("1.3", 40) * x)
    digits = {n._prec for n in sympy.integrate(f, x).atoms(sympy.Float)}
    assert digits == {f.atoms(sympy.Float).pop()._prec}


def test_equal_numbers_in_both_forms():
    f = 1 / ((x - 1.3) * (x - sympy.Rational(13, 10)))
    assert is_antiderivative(f, x, sympy.integrate(f, x))


@pytest.mark.parametrize("f", [x * sympy.tan(1.3 * x), 1 / (x**4 + 3.1)])
def test_definite(f):
    value = sympy.integrate(f, (x, 0, 1))
    assert not value.has(*UNDEFINED)
    assert abs(sympy.N(value) - sympy.N(sympy.Integral(f, (x, 0, 1)))) < 1e-9


def test_floats_reach_every_coefficient():
    answer = sympy.integrate(-2.4 * sympy.exp(8 * x) - 3 * sympy.exp(x / 4), x)
    assert {type(t.as_coeff_Mul()[0]) for t in answer.args} == {sympy.Float}
    n = sympy.Symbol("n", integer=True, nonzero=True)
    value = sympy.integrate(-0.5 * x * sympy.sin(n * sympy.pi * x / 2), (x, -2, 0))
    assert value.has(sympy.Float)
