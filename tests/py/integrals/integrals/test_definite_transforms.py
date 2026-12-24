"""Definite integrals by Mellin transforms, beta functions, and limits of
antiderivatives. Every value is compared with an independent quadrature."""

import mpmath
import pytest

from sympy_bela.sympy import (
    Catalan, I, Integral, Piecewise, Rational, S, Symbol, acot, asin, atan, beta, cos, cosh, exp, gamma,
    integrate, lambdify, log, nan, oo, pi, sin, sinh, sqrt, symbols, tan, zeta,
)

x, s = symbols("x s")
p = Symbol("p", positive=True)
q = Symbol("q", positive=True)

VALUES = [
    (x**3 / (exp(x) - 1), 0, oo, pi**4 / 15),
    (x / (exp(x) + 1), 0, oo, pi**2 / 12),
    (x / (exp(x) - 1), 0, oo, pi**2 / 6),
    (x**2 / (exp(x) - 1), 0, oo, 2 * zeta(3)),
    (sqrt(x) / (exp(x) - 1), 0, oo, sqrt(pi) * zeta(Rational(3, 2)) / 2),
    (x**4 * exp(x) / (exp(x) - 1) ** 2, 0, oo, 4 * pi**4 / 15),
    (x**2 * exp(x) / (exp(x) + 1) ** 2, -oo, oo, pi**2 / 3),
    (x / sinh(x), 0, oo, pi**2 / 4),
    (x**2 / cosh(x), 0, oo, pi**3 / 8),
    (x / cosh(x), 0, oo, 2 * Catalan),
    (x**2 / cosh(x), -oo, oo, pi**3 / 4),
    (exp(x / 3) / (1 + exp(x)), -oo, oo, 2 * sqrt(3) * pi / 3),
    (log(1 - exp(-x)), 0, oo, -(pi**2) / 6),
    (log(1 + exp(-x)), 0, oo, pi**2 / 12),
    (log(sin(x)), 0, pi / 2, -pi * log(2) / 2),
    (log(cos(x)), 0, pi / 2, -pi * log(2) / 2),
    (log(sin(x)), 0, pi, -pi * log(2)),
    (log(tan(x)), 0, pi / 2, 0),
    (log(sin(x)) ** 2, 0, pi / 2, pi**3 / 24 + pi * log(2) ** 2 / 2),
    (atan(x) / x, 0, 1, Catalan),
    (log(x) / (1 + x**2), 0, 1, -Catalan),
    (log(x) ** 2 / (1 + x**2), 0, 1, pi**3 / 16),
    (log(x) ** 2 / (1 + x**2), 0, oo, pi**3 / 8),
    (log(x) ** 4 / (1 + x**2), 0, oo, 5 * pi**5 / 32),
    (log(x) / (1 + x) ** 3, 0, oo, -S.Half),
    (log(x) / (x**2 - 1), 0, 1, pi**2 / 8),
    (log(x) / sqrt(1 - x**2), 0, 1, -pi * log(2) / 2),
    (sqrt(tan(x)), 0, pi / 2, pi / sqrt(2)),
    (sqrt(sin(x)), 0, pi / 2, 2 * sqrt(2) * pi ** Rational(3, 2) / gamma(Rational(1, 4)) ** 2),
    (cos(x) / (1 + x**2), -oo, oo, pi * exp(-1)),
]


@pytest.mark.parametrize("f, a, b, value", VALUES, ids=str)
def test_value(f, a, b, value):
    found = integrate(f, (x, a, b))
    assert not found.has(Integral)
    assert not found.has(I)
    assert abs((found - value).evalf()) < 1e-12


@pytest.mark.parametrize("f, a, b", [
    (sin(x) ** 5 * cos(x) ** Rational(1, 3), 0, pi / 2),
    (log(sin(x)) * log(cos(x)), 0, pi / 2),
    (x**2 / sinh(x) ** 2, 0, oo),
    (log(x) * log(1 - x), 0, 1),
    (log(x) ** 2 / (1 + x + x**2), 0, oo),
    (1 / sqrt(1 - x**4), 0, 1),
], ids=str)
def test_against_quadrature(f, a, b):
    found = integrate(f, (x, a, b))
    assert not found.has(Integral)
    ends = [mpmath.mpf(0), mpmath.pi / 2 if b == pi / 2 else mpmath.inf if b == oo else 1]
    wanted = mpmath.quad(lambdify(x, f, "mpmath"), ends)
    assert abs(complex(found.evalf()) - complex(wanted)) < 1e-8


def value_at(e, values):
    return complex(e.subs(values).doit().evalf())


def test_powers_and_scales():
    found = integrate(x ** (p - 1) / (exp(q * x) + 1), (x, 0, oo))
    values = {p: Rational(5, 2), q: Rational(3, 2)}
    wanted = mpmath.quad(lambda t: t**1.5 / (mpmath.exp(1.5 * t) + 1), [0, 1, mpmath.inf])
    assert abs(value_at(found, values) - complex(wanted)) < 1e-9

    found = integrate(x**3 / (exp(q * x) - 1), (x, 0, oo))
    assert (found - pi**4 / (15 * q**4)).simplify() == 0

    found = integrate(log(x) / (x**2 + q**2), (x, 0, oo))
    assert (found - pi * log(q) / (2 * q)).simplify() == 0


def test_conditions_on_the_power():
    found = integrate(x ** (s - 1) / (exp(x) - 1), (x, 0, oo))
    assert isinstance(found, Piecewise)
    assert found.subs(s, 4) == pi**4 / 15
    # Divergent at 0.
    assert found.subs(s, S.Half).has(Integral)
    found = integrate(sin(x) ** (p - 1) * cos(x) ** (q - 1), (x, 0, pi / 2))
    values = {p: Rational(7, 3), q: Rational(1, 2)}
    wanted = (beta(p / 2, q / 2) / 2).subs(values).doit().evalf()
    assert abs(value_at(found, values) - complex(wanted)) < 1e-10


@pytest.mark.parametrize("f, a, b", [
    (1 / (exp(x) - 1), 0, oo),
    (1 / x, -1, 1),
    (1 / (x - 1), 0, 2),
    (x / (x**2 - 1), 0, oo),
    (1 / (exp(x) - 2), 0, oo),
    (x / (exp(x) - 2), 0, oo),
    (log(x) / (x - 2), 0, oo),
    (log(x) / x, 0, 1),
    (log(x) / (1 - x) ** 2, 0, 1),
    (tan(x), 0, pi),
    (1 / sin(x), 0, pi),
    (x ** (-2), -1, 1),
], ids=str)
def test_divergent_integrals_have_no_finite_value(f, a, b):
    found = integrate(f, (x, a, b))
    assert found.has(Integral) or found is nan or found.is_infinite


@pytest.mark.parametrize("f, a, b", [
    (x**x, 0, 1),
    (x ** (x + 1), 0, 1),
    (x ** (-x), 0, 1),
    (x**x * log(x), 0, 2),
    (2 * x**x, 0, 3),
    ((1 + x) ** (-x), 0, 1),
    (x ** (1 / x), 0, 1),
    ((1 + x * x) ** (-2), 0, 1),
    (exp(x * x), 0, 1),
], ids=str)
def test_the_variable_in_base_and_exponent(f, a, b):
    found = integrate(f, (x, a, b))
    # No answer may keep the variable of integration.
    assert x not in found.free_symbols
    wanted = mpmath.quad(lambdify(x, f, "mpmath"), [a, (a + b) / mpmath.mpf(2), b])
    if not found.has(Integral):
        assert abs(complex(found.evalf()) - complex(wanted)) < 1e-8


def test_antiderivative_with_a_jump():
    # atan(sqrt(3)*tan(x/2)/3) jumps at pi.
    found = integrate(1 / (2 + cos(x)), (x, 0, 2 * pi))
    assert abs(found.evalf() - (2 * pi / sqrt(3)).evalf()) < 1e-12


def test_asin_over_x():
    assert abs((integrate(asin(x) / x, (x, 0, 1)) - pi * log(2) / 2).evalf()) < 1e-12


r, a = symbols("r a", real=True)


@pytest.mark.parametrize("g, low, high", [
    (atan(x), -1, 0),
    (acot(x), 0, 1),
    (log(1 + x), -1, 0),
    (log(1 + x**2), -2, 0),
    (log(1 + 1 / x), 0, 1),
    (1 / (1 + x), 0, 1),
    (x / (1 + x) ** 2, -1, 1),
    (exp(-x) - 1, -1, 0),
], ids=str)
def test_transforms_have_a_value_only_where_they_converge(g, low, high):
    found = integrate(x ** (r - 1) * g, (x, 0, oo))
    for at in [Rational(-9, 4), Rational(-5, 4), Rational(-1, 2), Rational(-1, 3), Rational(1, 3),
               Rational(1, 2), Rational(5, 4)]:
        there = found.subs(r, at)
        if there.has(Integral):
            continue
        if low < at < high:
            f = lambdify(x, x ** (at - 1) * g, "mpmath")
            wanted = mpmath.quad(lambda t: f(mpmath.exp(t)) * mpmath.exp(t), range(-160, 161, 10))
            assert abs(complex(there.evalf()) - complex(wanted)) < 1e-6
        else:
            assert not there.evalf().is_finite


def test_a_parameter_of_either_sign():
    # Divergent at x = 1/a**2 for a < 0, and pi*sign(a)/2 without the pole.
    assert integrate(1 / (sqrt(x) * (1 + a * x)), (x, 0, oo)).subs(a, -2).has(Integral, nan, oo)
    found = integrate(a / (a**2 + x**2), (x, 0, oo))
    for value in (Rational(-3, 2), Rational(2, 3)):
        assert abs(found.subs(a, value).evalf() - pi.evalf() / 2 * (1 if value > 0 else -1)) < 1e-12
