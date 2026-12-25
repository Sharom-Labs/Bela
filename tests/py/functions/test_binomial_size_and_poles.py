"""Binomials: bounded automatic evaluation, and poles only where proved."""

from math import comb

import pytest
from sympy_bela.sympy import Integer, Rational, Symbol, binomial, zoo


@pytest.mark.parametrize("args", ((10**20, 10**10), (10**9, 10**8), (Rational(1, 2), 10**9), (-(10**20), 10**10)))
def test_huge_binomial_stays_unevaluated(args):
    assert binomial(*args).func is binomial


def test_values_and_reflection():
    for n in range(-6, 8):
        for k in range(8):
            expected = comb(n, k) if n >= 0 else (-1) ** k * comb(k - n - 1, k)
            assert binomial(Integer(n), k) == expected
    assert binomial(10**20, 3) == comb(10**20, 3)


def test_unknown_lower_argument_is_not_a_pole():
    y = Symbol("y")
    assert binomial(-1, y).subs(y, 2) == 1
    assert binomial(-1, Symbol("h", integer=False, real=True)) is zoo
