"""Limits of functions whose arguments oscillate or have a symbol."""

import pytest
from sympy_bela.sympy import (
    Limit,
    Rational,
    Symbol,
    besseli,
    besselk,
    exp,
    limit,
    nan,
    oo,
    pi,
    polylog,
    sin,
    sqrt,
)

x = Symbol("x")
p = Symbol("p", positive=True)


@pytest.mark.parametrize("order", [2, 3])
@pytest.mark.parametrize("shift", [Rational(-1, 2), Rational(1, 2)])
def test_a_polylogarithm_never_has_nan_in_its_limit(order, shift):
    # Gave polylog(3, nan).
    e = polylog(order, sin(x) / x + shift)
    result = limit(e, x, oo)
    assert not result.has(nan)
    assert result in (Limit(e, x, oo, "-"), limit(polylog(order, x), x, shift))


@pytest.mark.parametrize("order", [p, 3 * p, Symbol("nu")])
def test_bessel_functions_of_a_symbolic_order(order):
    # Raised "TypeError: invalid input".
    grows = limit(besseli(order, x) * exp(-x) * sqrt(x), x, oo)
    assert grows == 1 / sqrt(2 * pi)
    decays = limit(besselk(order, x) * exp(x) * sqrt(x), x, oo)
    assert decays == sqrt(pi / 2)
