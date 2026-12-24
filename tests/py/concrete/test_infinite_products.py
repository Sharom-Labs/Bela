"""Infinite products of rational factors: values, divergence, and conditions."""

import mpmath
import pytest

from sympy_bela.sympy import (
    Product, Rational, S, Sum, Symbol, cos, exp, lambdify, oo, pi, product, sin, symbols,
)

k, x, a, b = symbols("k x a b")

CONVERGENT = [
    ((k + 1) ** 2 / (k * (k + 2)), 1, 2),
    (1 - 1 / k**2, 2, S.Half),
    (1 - 1 / k**2, 1, 0),
    (4 * k**2 / (4 * k**2 - 1), 1, pi / 2),
    ((k**3 - 1) / (k**3 + 1), 2, Rational(2, 3)),
    (1 - 2 / (k * (k + 1)), 2, Rational(1, 3)),
    (1 + (-1) ** k / k, 2, 1),
    (1 - 1 / (2 * k) ** 2, 1, 2 / pi),
    (exp(1 / k**2), 1, exp(pi**2 / 6)),
]


@pytest.mark.parametrize("factor, start, value", CONVERGENT, ids=str)
def test_exact_value(factor, start, value):
    assert (product(factor, (k, start, oo)) - value).simplify() == 0


@pytest.mark.parametrize("factor, start", [
    (1 + 1 / k**2, 1),
    (1 + 1 / k**3, 1),
    (1 - 1 / k**4, 2),
    (1 + 1 / k**4, 1),
    (1 - 1 / (k + S.Half) ** 2, 0),
    (1 + (-1) ** (k + 1) / (2 * k - 1), 1),
    ((1 - 1 / k**2) * exp(1 / k**2), 2),
    ((4 * k - 1) * (4 * k + 1) / (4 * k) ** 2, 1),
], ids=str)
def test_value_against_partial_products(factor, start):
    value = product(factor, (k, start, oo))
    assert not value.has(Product)
    f = lambdify(k, factor, "mpmath")
    count = 2000
    partial = mpmath.fprod(f(mpmath.mpf(j)) for j in range(start, start + 2 * count))
    assert abs(complex(value.evalf()) - complex(partial)) < 2 * abs(partial) / count


@pytest.mark.parametrize("factor, start, value", [
    (1 + 1 / k, 1, oo),
    (1 - 1 / k, 2, 0),
    (k, 1, oo),
    (1 / k, 1, 0),
    (k - Rational(7, 2), 1, -oo),
    (k - 3, 1, 0),
    ((k + 1) / (2 * k + 1), 1, 0),
    ((2 * k + 1) / (k + 1), 1, oo),
], ids=str)
def test_divergent(factor, start, value):
    assert product(factor, (k, start, oo)) == value


@pytest.mark.parametrize("factor", [
    -1 - 1 / k**2,  # changes its sign for ever
    -(2 * k + 1) / (k + 1),
    1 / (k - 3),  # a pole
    (k + a) / (k + b),  # depends on a - b
], ids=str)
def test_without_a_value(factor):
    assert product(factor, (k, 1, oo)).has(Product)


def test_parameters():
    value = product(1 - x**2 / k**2, (k, 1, oo))
    assert (value.subs(x, Rational(1, 3)) - 3 * sin(pi / 3) / pi).simplify() == 0
    assert value.subs(x, 0) == 1
    assert value.subs(x, 2) == 0
    value = product(1 - 4 * x**2 / (pi**2 * (2 * k - 1) ** 2), (k, 1, oo))
    assert abs((value - cos(x)).subs(x, Rational(2, 5)).evalf()) < 1e-12
    m = Symbol("m", integer=True, positive=True)
    value = product(1 - 1 / k**2, (k, m, oo))
    for start in range(1, 5):
        assert value.subs(m, start).doit() == Rational(start - 1, start)


def test_unknown_roots_stay_unevaluated():
    n = Symbol("n")
    for stop in (n, oo):
        assert product((k**5 + k + 3) / k**5, (k, 1, stop)).has(Product)


def test_finite_products_are_kept():
    n = Symbol("n", integer=True, positive=True)
    value = product(1 - 1 / k**2, (k, 2, n))
    for stop in range(2, 7):
        assert value.subs(n, stop).doit() == Rational(stop + 1, 2 * stop)


def test_an_empty_range_comes_before_the_other_limits():
    x, y = symbols("x y")
    assert Product(x * y, (x, -oo, oo), (y, 1, 0)).doit() == 1
    assert Product(x * y, (y, 1, 0), (x, -oo, oo)).doit() == 1
    assert Sum(x * y, (x, -oo, oo), (y, 1, 0)).doit() == 0
    assert Sum(1 / (x - y), (x, -oo, oo), (y, 3, 2)).doit() == 0
