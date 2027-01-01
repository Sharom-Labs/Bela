"""Of a large order the incomplete gamma functions stay: their sums have as many
terms, and floats lose all digits in them."""

import pytest
from sympy_bela.sympy import (
    Float,
    Poly,
    Rational,
    exp,
    expand_func,
    factorial,
    integrate,
    lambdify,
    lowergamma,
    oo,
    symbols,
    uppergamma,
)

x = symbols("x", positive=True)
a = symbols("a", positive=True)


@pytest.mark.parametrize("function", [lowergamma, uppergamma])
@pytest.mark.parametrize("order", [100, Rational(199, 2), -Rational(199, 2)])
def test_a_sum_up_to_order_100(function, order):
    assert not function(order, x).has(function)


@pytest.mark.parametrize("function", [lowergamma, uppergamma])
@pytest.mark.parametrize("order", [101, 104, Rational(203, 2), -Rational(203, 2)])
def test_a_function_beyond(function, order):
    value = function(order, x)
    assert value.func is function and value.args == (order, x)
    expanded = expand_func(value)
    assert not expanded.has(function)
    assert abs(expanded.subs(x, 90).n(30) / value.subs(x, 90).n(30) - 1) < 1e-25
    assert abs(lambdify(x, value, "mpmath")(90) / value.subs(x, 90).n() - 1) < 1e-12
    sign = 1 if function is lowergamma else -1
    assert value.diff(x) == sign * x ** (order - 1) * exp(-x)


def test_the_polynomial():
    p = expand_func(uppergamma(104, x)) * exp(x)
    assert Poly(p.expand(), x).degree() == 103
    assert uppergamma(104, 0) == factorial(103)
    assert lowergamma(104, 0) == 0
    assert uppergamma(104, oo) == 0


def test_an_integral_with_digits():
    f = x**100 * uppergamma(3, a * x)
    found = integrate(f, x)
    assert found.has(lowergamma) or found.has(uppergamma)
    assert found.count_ops() < 100
    slope = found.diff(x)
    for point in (Rational(1, 2), 3, 20):
        at = {a: 2, x: point}
        assert abs(slope.subs(at).n(30) / f.subs(at).n(30) - 1) < 1e-20
    # The value itself with floats: the integral from 0 to 1.
    value = found.subs({a: Float(2), x: Float(1)}) - found.subs(a, 2).limit(x, 0)
    exact = integrate(f.subs(a, 2).rewrite(exp), (x, 0, 1)).n(20)
    assert abs(value / exact - 1) < 1e-6
