"""Families of integrals that need rules for exponentials, reciprocals of
trigonometric functions, and any function of a kind."""

import pytest
import sympy_bela.sympy as sp

a, b, c, d, f, x = sp.symbols("a b c d f x")
VALUES = {a: sp.Rational(7, 3), b: sp.Rational(6, 5), c: sp.Rational(2, 7)}
VALUES |= {d: sp.Rational(3, 4), f: sp.Rational(5, 3)}


@pytest.mark.parametrize(
    "integrand",
    [
        x * sp.exp(x) / (a + b * sp.exp(x) + c * sp.exp(2 * x)),
        x / (a + b * sp.sin(x)),
        x / (a + b * sp.cos(c * x)),
        x * sp.sech(x) ** 3,
        x * sp.csch(a + b * x) ** 3,
        sp.sqrt(a + b * sp.csch(x) ** 2),
        sp.sqrt(a - b / sp.sin(x) ** 2),
        sp.sin(x) * sp.tan(x) / (1 + sp.cos(x)),
        x * sp.cosh(x) / (a + b * sp.csch(x)),
        sp.atanh(a + b * f ** (c + d * x)),
    ],
)
def test_the_derivative_is_the_integrand(integrand):
    answer = sp.integrate(integrand, x)
    assert not answer.has(sp.Integral)
    difference = (answer.diff(x) - integrand).subs(VALUES)
    for point in (sp.Rational(5, 7), sp.Rational(13, 9)):
        assert abs(sp.N(difference.subs(x, point))) < 1e-9


def test_answers_keep_the_functions_of_the_integrand():
    root = sp.sqrt(1 + sp.tan(x) ** 2)
    assert sp.integrate(root, x) == sp.asinh(sp.tan(x))
    assert sp.integrate(1 / root, x) == sp.tan(x) / root
    assert sp.integrate(x / sp.cos(x) ** 2, x) == x * sp.tan(x) + sp.log(sp.cos(x))


@pytest.mark.parametrize(
    "integrand",
    [
        (b * sp.tan(c * x) ** 4) ** a,
        sp.sec(x) / (a + b * sp.cot(x)),
        x * sp.sin(x) / (b + a * sp.cos(x)),
        x**2 / (a + b * sp.cos(x)) ** 2,
        (2 - x**2) * sp.exp(x / (x**2 + 2)) / (x**3 + 2 * x),
        x / sp.sech(x) ** sp.Rational(5, 2) - 3 * x / (5 * sp.sqrt(sp.sech(x))),
        (5 * sp.cos(x) ** 2 + 4 * sp.cos(x) - 1)
        / (4 * sp.cos(x) ** 3 - 3 * sp.cos(x) ** 2 - 4 * sp.cos(x) - 1),
        (a + b * sp.log(c * (d + f / sp.sqrt(x)))) ** sp.Rational(1, 2) / x**2,
    ],
)
def test_expanded_forms(integrand):
    answer = sp.integrate(integrand, x)
    assert not answer.has(sp.Integral)
    difference = (answer.diff(x) - integrand).subs(VALUES)
    for point in (sp.Rational(5, 7), sp.Rational(13, 9)):
        assert abs(sp.N(difference.subs(x, point))) < 1e-9


@pytest.mark.parametrize("function", [sp.csc, sp.sec, sp.cot, sp.tan, sp.csch, sp.sech])
@pytest.mark.parametrize("power", [sp.Rational(1, 2), sp.Rational(-1, 2)])
def test_parameters_for_which_the_sum_is_a_square(function, power):
    # `1 - csc(x)**2` is `-cot(x)**2`, and so on: another formula holds.
    integrand = (a + b * function(x) ** 2) ** power
    answer = sp.integrate(integrand, x)
    for values in ({a: 2, b: -2}, {a: -2, b: 2}, {a: 2, b: 2}, {a: 2, b: 3}):
        # One after the other, as a user would.
        found, wanted = answer, integrand
        for symbol, value in values.items():
            found, wanted = found.subs(symbol, value), wanted.subs(symbol, value)
        gap = found.diff(x) - wanted
        assert abs(sp.N(gap.subs(x, sp.Rational(5, 7)))) < 1e-9


@pytest.mark.parametrize(
    "integrand",
    [
        (d + f * x) * sp.atan(c * x) ** 3 / (1 + c**2 * x**2),
        sp.atanh(c * x) ** 3 / (d + f * x) ** 2,
    ],
)
def test_a_linear_factor_is_split_before_partial_fractions(integrand):
    answer = sp.integrate(integrand, x)
    assert not answer.has(sp.Integral)
    gap = (answer.diff(x) - integrand).subs(VALUES)
    assert abs(sp.N(gap.subs(x, sp.Rational(5, 7)))) < 1e-9


def test_elliptic_integrals_with_complex_amplitudes_are_confirmed():
    # The value of the answer is real where its parts are not.
    integrand = x**6 / (a * x**3 + b * x) ** sp.Rational(3, 2)
    answer = sp.integrate(integrand, x)
    assert not answer.has(sp.Integral)
    values = {a: sp.Rational(-8, 9), b: sp.Rational(13, 7), x: sp.Rational(31, 100)}
    assert abs(sp.N((answer.diff(x) - integrand).subs(values))) < 1e-9
