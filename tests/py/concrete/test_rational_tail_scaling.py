"""Whole-term rational telescopers must not be split into partial fractions."""

import random

import pytest
from sympy_bela.sympy import Rational, Symbol, oo, prod, summation


@pytest.mark.parametrize("degree", [3, 4, 6, 10, 16, 24, 32, 48])
@pytest.mark.parametrize("lower", [1, 3, Rational(1, 2), -2])
def test_consecutive_product_tail(degree, lower):
    k = Symbol("k", integer=True)
    # Shift away from poles even for a negative lower limit. The expected
    # value follows by differencing 1/((degree-1)*prod(k+3+j, j<degree-1)).
    f = -Rational(7, 3) / prod(k + 3 + j for j in range(degree))
    expected = -Rational(7, 3) / (
        (degree - 1) * prod(lower + 3 + j for j in range(degree - 1))
    )
    assert summation(f, (k, lower, oo)) == expected


def test_seeded_rational_antidifferences():
    rng = random.Random(4107)
    k = Symbol("k", integer=True)
    for _ in range(8):
        shifts = [rng.randrange(1, 8) for _ in range(3)]
        c0, c1 = rng.randrange(-5, 6), rng.randrange(-5, 6)
        lower = Rational(rng.randrange(1, 5), rng.randrange(1, 4))

        def antidifference(x, c0=c0, c1=c1, shifts=tuple(shifts)):
            return (c0 + c1 * x) / prod(x + j for j in shifts)

        f = antidifference(k) - antidifference(k + 1)
        assert summation(f, (k, lower, oo)) == antidifference(lower)


@pytest.mark.parametrize("lower", [1, 2, Rational(1, 2)])
def test_nonconsecutive_rational_telescoper(lower):
    k = Symbol("k", integer=True)

    # A less structured rational antidifference: not a recognized product
    # family. Its consecutive difference has denominator degree eight.
    def antidifference(x):
        return (2 * x + 5) / ((x + 1) * (x + 3) * (x * x + 2 * x + 7))

    f = antidifference(k) - antidifference(k + 1)
    assert summation(f, (k, lower, oo)) == antidifference(Rational(lower))
