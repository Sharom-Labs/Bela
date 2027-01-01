"""Powers of noncommutative sums: multiplied out in order, or left alone."""

from itertools import product

import pytest
import sympy_bela.sympy as sp

A, B = sp.symbols("A B", commutative=False)
x = sp.Symbol("x")


@pytest.mark.parametrize("base", [A + B, A + 1, x * A + B + 1, A * B + B * A + x])
def test_a_power_too_large_to_hold_stays(base):
    power = base ** (10**9)
    assert sp.expand(power) == power


def test_every_word_has_its_own_term():
    words = [sp.Mul(*word) for word in product((A, B), repeat=5)]
    assert sp.expand((A + B) ** 5) == sp.Add(*words)


def test_powers_of_one_symbol_collect():
    terms = [sp.binomial(30, k) * A**k for k in range(31)]
    assert sp.expand((1 + A) ** 30) == sp.Add(*terms)
