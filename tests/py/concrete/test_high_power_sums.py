"""Infinite sums of high powers take no more work than those of low ones."""

import pytest
from sympy_bela.sympy import Sum, Symbol, oo, zeta


@pytest.mark.parametrize("k", [21, 61])
def test_sum_of_a_high_power_is_zeta(k):
    n = Symbol("n", integer=True)
    # The definition of zeta(k).
    assert Sum(n**-k, (n, 1, oo)).doit() == zeta(k)


def test_repeated_factors_still_telescope():
    n = Symbol("n", integer=True)
    # 1/n**2 - 1/(n + 1)**2 telescopes to 1.
    term = (2 * n + 1) / (n**2 * (n + 1) ** 2)
    assert Sum(term, (n, 1, oo)).doit() == 1
