"""Antiderivatives come in a short form: the derivative is the integrand, and
no form with more operations than one known by hand."""

import pytest

import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import N, Rational, count_ops, diff, integrate, symbols

x, a, k = symbols("x a k", positive=True)

SHORT = [
    ("1/tan(x)", "log(sin(x))"),
    ("sin(x)/cos(x)", "-log(cos(x))"),
    ("a*sin(k*x)/cos(k*x)", "-a*log(cos(k*x))/k"),
    ("sinh(x)/cosh(x)", "log(cosh(x))"),
    ("1/tanh(x)", "log(sinh(x))"),
    ("1/cosh(x)**2", "tanh(x)"),
    ("1/(3*sin(x) + 4*cos(x) + 5)", "-2/(tan(x/2) + 3)"),
    ("1/sqrt(3*x**2 + 4*x + 5)", "sqrt(3)*asinh(sqrt(11)*(3*x + 2)/11)/3"),
    ("1/sqrt(5 + 4*x - 3*x**2)", "sqrt(3)*asin(sqrt(19)*(3*x - 2)/19)/3"),
    ("x*exp(-k*x)", "-(k*x + 1)*exp(-k*x)/k**2"),
    (
        "x**3/sqrt(x**2 + x + 1)",
        "(x**2/3 - 5*x/12 - Rational(1, 24))*sqrt(x**2 + x + 1) + 7*asinh(sqrt(3)*(2*x + 1)/3)/16",
    ),
]


@pytest.mark.parametrize(("integrand", "short"), SHORT)
def test_antiderivative_is_right_and_short(integrand, short):
    names = {**vars(sympy_bela), "x": x, "a": a, "k": k}
    f, known = eval(integrand, names), eval(short, names)
    found = integrate(f, x)
    assert count_ops(found) <= count_ops(known)
    for at in (Rational(1, 3), Rational(6, 5), Rational(9, 4)):
        values = {x: at, a: Rational(5, 7), k: Rational(3, 8)}
        assert abs(N((diff(found, x) - f).subs(values))) < 1e-12


def test_trigonometric_values_have_no_polar_numbers():
    f = x**2 * sympy_bela.sqrt(25 - x**2)
    pi = sympy_bela.pi
    assert integrate(f, (x, -5, 5)) == 625 * pi / 8
    assert integrate(f, (x, -5, 0)) == 625 * pi / 16


def test_a_real_form_is_not_replaced_by_a_longer_one():
    f = sympy_bela.tan((a**2 + 3) * (x + k))
    found = integrate(f, x)
    assert count_ops(found) <= count_ops(sympy_bela.log(f**2 + 1) / (2 * (a**2 + 3)))
    # Real also where the cosine is negative.
    at = {x: Rational(1, 3), a: Rational(1, 2), k: Rational(1, 7)}
    assert N(sympy_bela.cos(f.args[0]).subs(at)) > 0
    at[x] = 1
    assert N(sympy_bela.cos(f.args[0]).subs(at)) < 0
    assert N(found.subs(at)).is_real
