"""Limits and series of functions of several arguments that vary together."""

import pytest
from sympy_bela.sympy import (
    Limit,
    PoleError,
    Rational,
    besseli,
    besselj,
    besselk,
    bessely,
    beta,
    erf,
    exp,
    factorial,
    hankel1,
    hankel2,
    hn1,
    hn2,
    hyper,
    jn,
    legendre,
    limit,
    lowergamma,
    marcumq,
    oo,
    rf,
    series,
    sqrt,
    symbols,
    uppergamma,
    yn,
)

x, y = symbols("x y")


@pytest.mark.parametrize("order", [2, 6])
@pytest.mark.parametrize("e", [uppergamma(x, x), uppergamma(x, x) + 1, beta(x, y)])
def test_series_stops_at_a_singular_constant_term(e, order):
    # uppergamma(x, x) ~ -log(x) - EulerGamma at 0, and the others ~ 1/x: none
    # has a Taylor series. An infinite constant term used to come out
    # as zoo in the answer.
    with pytest.raises(PoleError):
        series(e, x, 0, order)


@pytest.mark.parametrize("pole", [0, 1, 2])
def test_series_of_the_lower_gamma_function_at_its_poles(pole):
    at, bound = Rational(1, 1000), 1
    answer = series(lowergamma(x - pole, bound), x, 0, 3).removeO().subs(x, at)
    # The sum over k of (-1)**k/(k!*(s + k)) at s = x - pole.
    expected = sum((-1) ** k / (factorial(k) * (at - pole + k)) for k in range(25))
    assert abs(answer.evalf(25) - expected) < 1e-8


@pytest.mark.parametrize(
    "e",
    [uppergamma(x, x), uppergamma(x, 2 * x), beta(x, x), legendre(x, x)],
)
def test_growing_arguments_do_not_decide_a_limit(e):
    # uppergamma(a, oo) is 0 for a fixed a, but uppergamma(x, x) tends to oo.
    assert limit(e, x, oo) == Limit(e, x, oo, dir="-")


def test_limit_of_growing_hypergeometric_parameters_before_marcumq():
    e = hyper([x], [x + 1], x)
    assert limit(e, x, oo) == Limit(e, x, oo, dir="-")
    # The diagonal Q_1(x,x) equals (1 + exp(-x**2)*I_0(x**2))/2.
    assert limit(marcumq(1, x, x), x, oo) == Rational(1, 2)


def test_limit_of_exponentially_scaled_gaussian_tail():
    # Integration of the Gaussian tail gives |scaled tail| < 1/sqrt(pi*x).
    assert limit(exp(x) * (erf(sqrt(x)) - 1), x, oo) == 0


@pytest.mark.parametrize(
    ("f", "order", "argument", "answer"),
    [
        (besselk, x**2, x, oo),
        (besselk, 2 * x, x, oo),
        (besselk, x, x, 0),
        (besselk, x, 2 * x, 0),
        (besseli, x**2, x, 0),
        (besseli, x**2 + x, x, 0),
        (besseli, 2 * x, x, 0),
        (besseli, x, x, oo),
        (besseli, x, 2 * x, oo),
        (besselj, x**2, x, 0),
        (jn, x**2, x, 0),
    ],
)
def test_limit_of_growing_bessel_order_and_argument(f, order, argument, answer):
    assert limit(f(order, argument), x, oo) == answer


def test_joint_bessel_growth_toward_negative_infinity():
    # The order is real along the approach even though substituting -oo
    # into x**2 + x itself gives nan.
    assert limit(besseli(x**2 + x, abs(x)), x, -oo) == 0


@pytest.mark.parametrize("f", [bessely, hankel1, hankel2, yn, hn1, hn2])
def test_growing_order_does_not_use_fixed_order_bessel_asymptotics(f):
    e = f(x**2, x)
    assert limit(e, x, oo) == Limit(e, x, oo, dir="-")


def test_joint_bessel_growth_at_a_finite_point():
    assert limit(besseli(1 / x**2, 1 / x), x, 0) == 0


def test_rising_factorial_with_both_arguments_growing():
    assert limit(rf(x, x), x, oo) == oo
