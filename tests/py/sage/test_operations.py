"""Integrals, limits, sums, and products with `algorithm="bela"`. Run with `just test-sage`."""

# The fixture `bela` is imported by name.
# ruff: noqa: F401, F811

import pytest

from tests.py.sage._support import bela, close, number, same  # isort:skip
from sage.all import (
    QQ,
    SR,
    arctan,
    assume,
    binomial,
    cos,
    exp,
    function,
    heaviside,
    infinity,
    integral,
    integrate,
    limit,
    log,
    pi,
    piecewise,
    product,
    sin,
    sinh,
    sqrt,
    unsigned_infinity,
)
from sage.all import sum as sage_sum

x, y, k, a, n = SR.var("x, y, k, a, n")
f = function("f")
oo = infinity
POINTS = [{"x": 0.3, "a": 1.7}, {"x": 1.9, "a": 0.4}, {"x": 2.6 + 0.8j, "a": 3.1}]


def is_infinity(value, sign):
    return SR(value).is_infinity() and SR(value) == sign * oo


# Integrals


@pytest.mark.parametrize(
    ("integrand", "value"),
    [
        (x**2 * exp(-7 * x), -(49 * x**2 + 14 * x + 2) / 343 * exp(-7 * x)),
        (1 / (x**2 + 6 * x + 34), arctan((x + 3) / 5) / 5),
        (
            exp(3 * x) * cos(5 * x),
            exp(3 * x) * (3 * cos(5 * x) + 5 * sin(5 * x)) / 34,
        ),
    ],
)
def test_antiderivatives(bela, integrand, value):
    result = integrate(integrand, x, **bela)
    assert same(result.derivative(x), integrand, POINTS)
    difference = result - value
    assert close(number(difference, x=0.3), number(difference, x=1.9))


@pytest.mark.parametrize(
    ("integrand", "start", "end", "value"),
    [
        (x * exp(-3 * x), 0, oo, QQ(1) / 9),
        (abs(x - 3), 0, 7, QQ(25) / 2),
        (exp(-5 * x**2 + 2 * x), -oo, oo, sqrt(pi / 5) * exp(QQ(1) / 5)),
        (1 / (x - 2), 3, 9, log(7)),
        (heaviside(x - 3), 1, 7, 4),
    ],
)
def test_definite_integrals(bela, integrand, start, end, value):
    for result in (
        integrate(integrand, x, start, end, **bela),
        integral(integrand, (x, start, end), **bela),
        integrand.integrate(x, start, end, **bela),
    ):
        assert same(result, value)


def test_divergent_integrals(bela):
    assert is_infinity(integrate(4 / x, x, 3, oo, **bela), 1)
    assert is_infinity(integrate(-4 / x, x, 3, oo, **bela), -1)
    # The two sides of the pole don't cancel.
    assert str(integrate(1 / x, x, -1, 1, **bela)) == "NaN"


def test_unknown_integrals_stay(bela):
    result = integrate(x ** (x + 3), x, **bela)
    assert "integrate" in str(result)
    assert bool(result.derivative(x) == x ** (x + 3))
    result = integrate(f(x) + 6 * x, x, **bela)
    assert bool(result.derivative(x) == f(x) + 6 * x)


def test_piecewise_integrand(bela):
    steps = piecewise([((0, 3), x), ([3, 7], SR(9))])
    assert steps.integrate(x, 0, 7, **bela) == QQ(81) / 2


# Limits


@pytest.mark.parametrize(
    ("body", "point", "value"),
    [
        ((exp(5 * x) - 1) / (3 * x), 0, QQ(5) / 3),
        ((1 - 4 / x) ** (3 * x), oo, exp(-12)),
        (sqrt(x**2 + 9 * x) - x, oo, QQ(9) / 2),
        ((a**2 - x**2) / (x - a), a, -2 * a),
    ],
)
def test_limits(bela, body, point, value):
    for result in (
        limit(body, x=point, **bela),
        limit(body, x, point, **bela),
        body.limit(x=point, **bela),
    ):
        assert same(result, value, POINTS)


def test_one_sided_limits(bela):
    jump = abs(x - 7) / (x - 7)
    for words, value in (
        (("plus", "+", "right", "above"), 1),
        (("minus", "-", "left", "below"), -1),
    ):
        for word in words:
            assert limit(jump, x=7, dir=word, **bela) == value
            assert is_infinity(limit(5 / (x - 2), x=2, dir=word, **bela), value)
    assert str(limit(jump, x=7, **bela)) == "und"
    assert SR(limit(5 / (x - 2), x=2, **bela)).pyobject() is unsigned_infinity
    assert is_infinity(limit(5 / (x - 2) ** 2, x=2, **bela), 1)


def test_limits_without_a_value(bela):
    assert str(limit(cos(7 / x), x=0, **bela)) == "ind"
    assert str(limit(f(x), x=6, **bela)) == "limit(f(x), x, 6)"
    # The sign of a decides.
    for word in ("+", "-"):
        assert "limit" in str(limit(a / x, x=0, dir=word, **bela))


def test_limit_forms_and_errors(bela):
    assert limit((7 * x).function(x), x=2, **bela)(5) == 14
    assert limit(3, x=2, **bela) == 3
    with pytest.raises(ValueError):
        limit(3 * x, 7, 7, **bela)
    for arguments, options in (
        ((), {"x": 7, "y": 2}),
        ((), {}),
        ((x, 7), {"x": 7}),
        ((), {"x": 7, "dir": "sideways"}),
        ((), {"x": 7, "taylor": True}),
    ):
        with pytest.raises(ValueError):
            limit(3 * x, *arguments, **options, **bela)


# Sums


def test_sums(bela):
    for term, start, end, value in (
        (k * (k + 3), 1, n, n * (n + 1) * (n + 5) / 3),
        ((QQ(2) / 7) ** k, 3, oo, QQ(8) / 245),
        (1 / (k * (k + 4)), 1, oo, QQ(25) / 48),
        (k**2, 4, 6, 77),
    ):
        result = sage_sum(term, k, start, end, **bela)
        assert same(result, value, [{"n": 6}, {"n": 11}])
    assert is_infinity(sage_sum(9 / (k + 7), k, 1, oo, **bela), 1)
    assert is_infinity(sage_sum(-9 / (k + 7), k, 1, oo, **bela), -1)


def test_sum_with_a_condition(bela):
    result = sage_sum(binomial(n, k) * 3**k, k, 0, n, **bela)
    for value in (0, 1, 5):
        assert result.subs(n=value) == 4**value


@pytest.mark.parametrize(
    ("start", "end", "value"),
    [
        (0, QQ(5) / 2, 3),
        (3, 1, 0),
        (5, -5, 0),
        (QQ(1) / 2, QQ(7) / 2, 8),
        (0, pi, 6),
        (n, n + QQ(1) / 2, n),
        (n + 3, n, 0),
        (oo, 3, 0),
    ],
)
def test_sums_have_whole_steps(bela, start, end, value):
    assert bool(sage_sum(k, k, start, end, **bela) == value)


def test_sum_forms_and_errors(bela):
    assert sage_sum(k, "k", 3, 9, **bela) == 42
    assert (3 * k).sum(k, 3, 9, **bela) == 126
    assert sage_sum([3, 4, 5]) == 12
    assert str(sage_sum(k, k, 3, 9, hold=True, **bela)) == "sum(k, k, 3, 9)"
    assert str(sage_sum(f(k), k, 2, n, **bela)) == "sum(f(k), k, 2, n)"
    with pytest.raises(ValueError):
        sage_sum(k, 3, 3, 9, **bela)
    with pytest.raises(ValueError):
        sage_sum(k, k, k, 9, **bela)


# Products


@pytest.mark.parametrize(
    "factor",
    [
        k,
        k * (k + 3),
        k - 4,
        (k - 2) * (k - 5),
        2 * k - 1,
        k**2 + 1,
        k + a,
        a**k,
        (k + 1) / k,
        k + n,
        k - n,
        f(k),
    ],
)
def test_products_are_partial_products(bela, factor):
    result = product(factor, k, 1, n, **bela)
    for last in range(8):
        expected = SR(1)
        for step in range(1, last + 1):
            expected *= factor.subs(n=last).subs(k=step)
        found = result.subs(n=last)
        if factor == f(k):
            assert bool(found.unhold() == expected)
        else:
            assert same(found, expected, POINTS)


def test_infinite_products(bela):
    for factor, start, value in (
        (1 + 1 / k**2, 1, sinh(pi) / pi),
        (1 - 1 / k**2, 2, QQ(1) / 2),
        (1 - a**2 / k**2, 1, sin(pi * a) / (pi * a)),
        (QQ(1) / 3, 1, 0),
    ):
        assert same(product(factor, k, start, oo, **bela), value, POINTS)
    assert is_infinity(product(k, k, 1, oo, **bela), 1)
    assert "product" in str(product(SR(-1), k, 1, oo, **bela))


@pytest.mark.parametrize(
    ("start", "end", "value"),
    [
        (3, 5, 60),
        (3, 1, 1),
        (5, -5, 1),
        (1, QQ(9) / 2, 24),
        (QQ(1) / 2, 3, QQ(15) / 8),
        (n, n + 1, n**2 + n),
        (n + 3, n, 1),
        (oo, 3, 1),
    ],
)
def test_products_have_whole_steps(bela, start, end, value):
    assert bool(product(k, k, start, end, **bela) == value)


def test_product_forms_and_errors(bela):
    assert product(k, "k", 2, 4, **bela) == 24
    assert (3 * k).prod(k, 1, 3, **bela) == 162
    assert product([3, 4, 5]) == 60
    assert str(product(k, k, 3, 9, hold=True, **bela)) == "product(k, k, 3, 9)"
    assert str(product(f(k), k, 2, n, **bela)) == "product(f(k), k, 2, n)"
    with pytest.raises(ValueError):
        product(k, 3, 3, 9, **bela)
    with pytest.raises(ValueError):
        product(k, k, k, 9, **bela)


def test_a_sum_that_no_number_describes(bela):
    assert "sum" in str(sage_sum(a, k, 1, oo, **bela))


def test_assumptions_reach_bela(bela):
    assume(a > 2)
    assert same(integrate(exp(-a * x), x, 0, oo, **bela), 1 / a, POINTS)
