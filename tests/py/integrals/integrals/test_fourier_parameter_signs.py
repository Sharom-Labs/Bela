"""Fourier integrals of rational functions for every sign of the frequency."""

import mpmath
import pytest

from sympy_bela.sympy import (
    I, Integral, Rational, Symbol, besselj, cos, erfc, exp, fourier_transform,
    integrate, inverse_fourier_transform, lambdify, oo, periodic_argument,
    pi, sin, sine_transform, symbols,
)
from sympy_bela.sympy.integrals import meijerint

x = symbols("x")
FREQUENCIES = {
    "plain": (symbols("a"), (2, -2, 0)),
    "real": (Symbol("a", real=True), (2, -2, 0)),
    "nonnegative": (Symbol("a", nonnegative=True), (2, 0)),
    "positive": (Symbol("a", positive=True), (2,)),
    "negative": (Symbol("a", negative=True), (-2,)),
}
FAMILIES = [
    (lambda a: cos(a * x) / (x**2 + 1), -oo),
    (lambda a: x * sin(a * x) / (x**2 + 1), -oo),
    (lambda a: cos(a * x) / (4 * x**2 + 1), -oo),
    (lambda a: cos(a * x) / (x**2 + 1) ** 2, -oo),
    (lambda a: x * sin(a * x) / (x**2 + 1), 0),
    (lambda a: sin(a * x) / x, 0),
    (lambda a: sin(a * x) / (x * (x**2 + 1)), 0),
    (lambda a: exp(I * a * x) / (x**2 + 1), -oo),
    (lambda a: exp(-I * a * x) / (x**2 + 1), -oo),
]


def quadrature(f, start):
    g = lambdify(x, f, "mpmath")
    total = mpmath.quadosc(g, [0, mpmath.inf], omega=2)
    if start == -oo:
        total += mpmath.quadosc(lambda t: g(-t), [0, mpmath.inf], omega=2)
    return complex(total)


@pytest.mark.parametrize("name", FREQUENCIES)
@pytest.mark.parametrize("family, start", FAMILIES)
def test_value(family, start, name):
    a, values = FREQUENCIES[name]
    found = integrate(family(a), (x, start, oo))
    for value in values:
        there = found.subs(a, value).doit()
        f = family(a).subs(a, value)
        if there.has(Integral) or value == 0:
            # At zero the integrand is rational.
            assert there == integrate(f, (x, start, oo))
            continue
        assert abs(complex(there.evalf()) - quadrature(f, start)) < 1e-6


@pytest.mark.parametrize("name", ["positive", "negative"])
def test_known_sign_has_a_value(name):
    a, _ = FREQUENCIES[name]
    size = a if name == "positive" else -a
    for family, value in (
        (cos(a * x) / (x**2 + 1), exp(-size)),
        (x * sin(a * x) / (x**2 + 1), exp(-size) * size / a),
        (exp(I * a * x) / (x**2 + 1), exp(-size)),
    ):
        found = integrate(family, (x, -oo, oo))
        assert not found.has(Integral)
        at = 2 if name == "positive" else -2
        assert abs((found - pi * value).subs(a, at).evalf()) < 1e-12


k = Symbol("k", negative=True)


def quad(f, *points):
    return complex(mpmath.quad(f, points))


# Coefficients with a declared negative factor: the arguments of the factors
# may add up to more than pi, the coefficient has the principal one.
@pytest.mark.parametrize("compute, at, value", [
    (lambda: fourier_transform(1 / (1 + x**2), x, k), Rational(-1, 2), mpmath.pi * mpmath.exp(-mpmath.pi)),
    (lambda: inverse_fourier_transform(2 / (4 * pi**2 * x**2 + 1), x, k), -2, mpmath.exp(-2)),
    (lambda: sine_transform(exp(-x), x, k), -2, -mpmath.sqrt(2 / mpmath.pi) * 2 / 5),
    (lambda: integrate(exp(k * (x**2 + 2 * x)), (x, -oo, oo)), -2, mpmath.sqrt(mpmath.pi / 2) * mpmath.exp(2)),
    (lambda: integrate(exp(k * (x**2 + 2 * x)), (x, 0, oo)), -2,
     quad(lambda t: mpmath.exp(-2 * (t * t + 2 * t)), 0, 1, mpmath.inf)),
    (lambda: integrate(exp(I * k * x**2), (x, -oo, oo)), -2,
     mpmath.sqrt(mpmath.pi / 2) * mpmath.expjpi(-0.25)),
    (lambda: integrate(besselj(1, k * x) * exp(-x), (x, 0, oo)), -2, (1 / mpmath.sqrt(5) - 1) / 2),
    (lambda: integrate(exp(-x) * erfc(-k * x), (x, 0, oo)), -2,
     quad(lambda t: mpmath.exp(-t) * mpmath.erfc(2 * t), 0, 1, mpmath.inf)),
])
def test_negative_coefficient(compute, at, value):
    found = compute()
    assert not found.has(Integral)
    assert abs(complex(found.subs(k, at).evalf()) - complex(value)) < 1e-9


@pytest.mark.parametrize("sign", [1, -1])
@pytest.mark.parametrize("coefficient", [k, k - 1, 3 * k, -k])
def test_oscillation_with_a_simple_pole(coefficient, sign):
    f = exp(sign * I * coefficient * x) / (x + 1)
    size = complex((sign * coefficient).subs(k, -2))
    omega = abs(size)
    re = mpmath.quadosc(lambda t: mpmath.cos(size.real * t) / (t + 1), [0, mpmath.inf], omega=omega)
    im = mpmath.quadosc(lambda t: mpmath.sin(size.real * t) / (t + 1), [0, mpmath.inf], omega=omega)
    found = [integrate(f, (x, 0, oo))]
    direct = meijerint.meijerint_definite(f, x, 0, oo)
    if direct is not None:
        found.append(direct[0])
    for value in found:
        assert abs(complex(value.subs(k, -2).evalf()) - complex(re, im)) < 1e-8


def test_argument_of_a_product_with_known_signs():
    assert periodic_argument(-k, 2 * pi) == 0
    assert periodic_argument(-k, oo) == 0
    assert periodic_argument(I * k, oo) == -pi / 2


@pytest.mark.parametrize("order", [Rational(1, 4), Rational(-1, 4)])
def test_half_line_with_a_negative_frequency(order):
    a = symbols("a")
    f = sin(k * x) * (x**2 - 1) ** (-a - Rational(1, 2))
    found = integrate(f, (x, 1, oo), meijerg=True, conds="none").simplify()
    nu = float(order)
    value = -mpmath.sqrt(mpmath.pi) / 2 * mpmath.gamma(0.5 - nu) * mpmath.besselj(nu, 2)
    assert abs(complex(found.subs({k: -2, a: order}).evalf()) - complex(value)) < 1e-12


def test_direct_transform_of_a_gaussian_with_a_negative_coefficient():
    value, _ = meijerint.meijerint_definite(exp(k * x**2 + 2 * k * x), x, -oo, oo)
    assert abs(complex(value.subs(k, -2).evalf()) - complex(mpmath.sqrt(mpmath.pi / 2) * mpmath.exp(2))) < 1e-9


@pytest.mark.parametrize("function", [cos, sin])
def test_unevaluated_integral_stays_as_it_is(function):
    f = function(k * x) / (x**2 + 2 * x + 2)
    found = integrate(f, (x, -oo, oo))
    assert not found.has(Integral) or found == Integral(f, (x, -oo, oo))
