"""Sums with harmonic numbers, by summation by parts."""

import pytest

from sympy_bela.sympy import (
    Sum, Symbol, binomial, harmonic, log, oo, pi, summation, symbols, zeta,
)

k, n = symbols("k n")
M = Symbol("M", integer=True, positive=True)


@pytest.mark.parametrize("term", [
    harmonic(k),
    k * harmonic(k),
    k**2 * harmonic(k),
    harmonic(k) ** 2,
    harmonic(k) ** 3,
    harmonic(k) / k,
    harmonic(k) / (k + 1),
    harmonic(k) / (k * (k + 1)),
    harmonic(k + 2),
    harmonic(k, 2),
    k * harmonic(k, 2),
    harmonic(k) * harmonic(k, 2),
], ids=str)
def test_finite(term):
    value = summation(term, (k, 1, n))
    assert not value.has(Sum)
    for stop in range(1, 8):
        assert value.subs(n, stop).doit() == sum(term.subs(k, j) for j in range(1, stop + 1))


def test_sum_of_harmonic_numbers():
    value = summation(harmonic(k), (k, 1, n))
    assert (value - (n + 1) * harmonic(n) + n).expand() == 0


@pytest.mark.parametrize("term, value", [
    (harmonic(k) / 2**k, 2 * log(2)),
    (harmonic(k) / (k * (k + 1)), pi**2 / 6),
    (harmonic(k) / k**2, 2 * zeta(3)),
    (harmonic(k) / k**3, pi**4 / 72),
    (harmonic(k), oo),
], ids=str)
def test_infinite(term, value):
    assert summation(term, (k, 1, oo)) == value


@pytest.mark.parametrize("term", [
    (-1) ** k * binomial(M, k) * harmonic(k),
    binomial(M, k) * harmonic(k),
], ids=str)
def test_binomial_factor_does_not_raise(term):
    value = summation(term, (k, 0, M))
    for stop in range(1, 5):
        wanted = sum(term.subs(M, stop).subs(k, j) for j in range(stop + 1))
        assert value.subs(M, stop).doit() == wanted
