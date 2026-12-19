"""Numeric evaluation of convergent sums through the SymPy interface."""

import pytest
from sympy_bela import sympy as sp

k = sp.Symbol("k", integer=True)


@pytest.mark.parametrize(
    ("term", "start", "head"),
    [
        # Root-test tails: |term| <= c * q**k from some N on, with q < 1.
        (1 / k**k, 1, 60),
        (3 * 2 ** (-k), 0, 200),
        (k ** (-2 * k), 1, 40),
    ],
)
def test_infinite_sum_with_a_root_test_tail_encloses_the_value(term, start, head):
    value = sp.Sum(term, (k, start, sp.oo)).evalf(12)
    # Compare with an independently summed exact prefix.
    partial = sum(term.subs(k, j) for j in range(start, head))
    assert abs(value - partial.evalf(16)) < sp.Rational(1, 10**10)


def test_infinite_sum_of_a_geometric_series_is_exact_to_its_digits():
    assert str(sp.Sum(3 * 2 ** (-k), (k, 0, sp.oo)).evalf()) == "6.00000000000000"
