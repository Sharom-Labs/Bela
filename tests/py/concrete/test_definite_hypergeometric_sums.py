"""Sums of hypergeometric terms over their whole support."""

import pytest

from sympy_bela.sympy import (
    Abs, Contains, Integer, Naturals0, Piecewise, Rational, S, Sum, Symbol, asinh, binomial, factorial,
    gamma, lambdify, limit, oo, pi, summation, symbols,
)

k, n, x = symbols("k n x")
N = Symbol("N", integer=True, nonnegative=True)
M = Symbol("M", integer=True, positive=True)


def direct(term, stop, symbol, value):
    term = term.subs(symbol, value)
    top = stop.subs(symbol, value)
    return sum((term.subs(k, j) for j in range(int(top) + 1)), Integer(0))


TERMS = [
    binomial(N, k),
    k * binomial(N, k),
    k**2 * binomial(N, k),
    2**k * binomial(N, k),
    binomial(N, k) ** 2,
    k * binomial(N, k) ** 2,
    k**2 * binomial(N, k) ** 2,
    (-1) ** k * binomial(N, k),
    (-1) ** k * binomial(N, k) ** 2,
    (-1) ** k * binomial(N, k) / (k + 1),
    binomial(N, k) / (k + 1),
    binomial(2 * N, 2 * k),
    binomial(2 * k, k) * binomial(2 * N - 2 * k, N - k),
    (-1) ** k * binomial(N, k) * binomial(2 * N - 2 * k, N),
    (-1) ** k * binomial(N, k) * binomial(2 * k, k) / 4**k,
]


@pytest.mark.parametrize("term", TERMS, ids=str)
def test_closed_form_from_zero_on(term):
    value = summation(term, (k, 0, N))
    assert not value.has(Sum)
    for j in range(8):
        there = value.subs(N, j).doit()
        assert abs((there - direct(term, N, N, j)).evalf()) < 1e-9


def test_dixon():
    term = (-1) ** k * binomial(2 * N, k) ** 3
    value = summation(term, (k, 0, 2 * N))
    assert not value.has(Sum)
    for j in range(5):
        assert value.subs(N, j).doit() == direct(term, 2 * N, N, j)


@pytest.mark.parametrize("term", [
    binomial(n, k), 2**k * binomial(n, k), k * binomial(n, k), binomial(n, k) ** 2,
], ids=str)
def test_plain_symbol_has_the_exact_condition(term):
    value = summation(term, (k, 0, n))
    assert isinstance(value, Piecewise)
    assert value.args[0].cond == Contains(n, Naturals0)
    for j in range(6):
        assert value.subs(n, j).doit() == direct(term, n, n, j)
    # Sums to -1 are empty, and the closed form isn't zero there.
    assert value.subs(n, -1).doit() == 0
    assert value.subs(n, S.Half).has(Sum)


def test_integer_symbol():
    i = Symbol("i", integer=True)
    value = summation(2**k * binomial(i, k), (k, 0, i))
    assert value.subs(i, 4) == 81
    assert value.subs(i, 0) == 1
    assert value.subs(i, -1).doit() == 0


def test_parameter():
    value = summation(x**k * binomial(N, k), (k, 0, N))
    for j in range(5):
        assert (value.subs(N, j) - (1 + x) ** j).expand() == 0


@pytest.mark.parametrize("term, value", [
    (1 / (k**2 * binomial(2 * k, k)), pi**2 / 18),
    ((-1) ** k / (k**2 * binomial(2 * k, k)), -2 * asinh(S.Half) ** 2),
], ids=str)
def test_infinite(term, value):
    assert abs((summation(term, (k, 1, oo)) - value).evalf()) < 1e-12


@pytest.mark.parametrize("term, start", [
    (1 / (k**3 * binomial(2 * k, k)), 1),
    (factorial(k) ** 3 / factorial(3 * k), 0),
    (gamma(k + Rational(1, 3)) / factorial(k) / (k + 2) ** 2 / 5**k, 0),
], ids=str)
def test_series_without_a_formula_do_not_raise(term, start):
    value = summation(term, (k, start, oo))
    partial = sum(term.subs(k, j).evalf(20) for j in range(start, start + 40))
    assert Abs(value.evalf() - partial) < 1e-9


def test_plain_symbol_stays_usable():
    value = Sum(2**k * binomial(n, k), (k, 0, n)).doit()
    assert value.subs(n, 3) == 27
    assert value.subs(n, N) == 3**N
    assert (value - 3**n).simplify().subs(n, 5) == 0
    assert abs(value.evalf().subs(n, 2) - 9) < 1e-12
    for module in ("math", "numpy", "mpmath"):
        assert abs(lambdify(n, value, module)(3) - 27) < 1e-12


def test_natural_symbol_has_no_condition():
    assert Sum(2**k * binomial(N, k), (k, 0, N)).doit() == 3**N
    assert limit(Sum(binomial(N, k) / 2**N, (k, 0, N)).doit(), N, oo) == 1


def test_a_formula_without_exceptions_has_no_condition():
    value = Sum(factorial(n) / factorial(k), (k, 0, n)).doit()
    assert not value.has(Piecewise)
    for j in range(5):
        exact = sum(factorial(j) / factorial(i) for i in range(j + 1))
        assert abs((value.subs(n, j) - exact).evalf()) < 1e-12
    # 0 is wrong at n = 0.
    assert Sum((-1) ** k * binomial(n, k), (k, 0, n)).doit().subs(n, 0) == 1


@pytest.mark.parametrize(
    "base,zeros,lower,denominator",
    [(2, (0,), -1, 0), (3, (-1, 2), -3, 0), (2, (0, 2), -1, 5)],
)
def test_infinite_hypergeometric_sum_keeps_the_tail_after_zeros(
    base, zeros, lower, denominator
):
    from fractions import Fraction
    from math import prod

    term = prod(k - z for z in zeros) / base**k
    if denominator:
        term /= 2 * k + denominator
    got = summation(term, (k, lower, oo))
    assert not got.has(Sum)
    # Direct rational summation; after 119 every term of these series is
    # smaller than a fixed geometric tail with sum below 1e-29.
    expected = sum(
        prod(j - z for z in zeros)
        * Fraction(1, base) ** j
        / (2 * j + denominator if denominator else 1)
        for j in range(lower, 120)
    )
    assert abs(float(got) - float(expected)) < 1e-12
