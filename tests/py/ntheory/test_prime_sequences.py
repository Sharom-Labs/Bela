"""Prime enumeration uses exact half-open interval semantics."""

from math import isqrt

import pytest
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela.sympy import isprime, primepi, primerange


@given(st.lists(st.integers(-30, 300), min_size=3, max_size=3))
def test_prime_intervals_agree_with_trial_division_and_add(bounds):
    a, b, c = sorted(bounds)
    actual = list(primerange(a, c))
    expected = [
        n for n in range(max(2, a), c) if all(n % d for d in range(2, isqrt(n) + 1))
    ]
    assert actual == expected == [*primerange(a, b), *primerange(b, c)]


def test_prime_interval_at_the_word_boundary():
    high = 2**64
    lo = high - 128
    expected = [n for n in range(lo, high) if isprime(n)]
    assert list(primerange(lo, high)) == expected
    assert expected[-1] == 18_446_744_073_709_551_557


def test_dialect_primepi_out_of_budget_raises_instead_of_panicking():
    with pytest.raises(MemoryError):
        primepi(2**64)
