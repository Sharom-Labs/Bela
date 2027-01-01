"""Cyclotomic polynomials are irreducible; sums of powers are made of them."""

import pytest
import sympy_bela.sympy as sp
from sympy_bela.simplify.fu import TR8

x = sp.Symbol("x")


@pytest.mark.parametrize("n", [105, 1200])
def test_a_cyclotomic_polynomial_is_irreducible(n):
    p = sp.cyclotomic_poly(n, x)
    assert sp.factor_list(p) == (1, [(p, 1)])


def test_a_product_of_two_is_factored():
    # x**15 - 1 over x**3 - 1: the polynomials of 5 and 15.
    five = x**4 + x**3 + x**2 + x + 1
    fifteen = x**8 - x**7 + x**5 - x**4 + x**3 - x + 1
    assert sp.factor(x**12 + x**9 + x**6 + x**3 + 1) == five * fifteen


def test_trigsimp_of_a_high_power():
    e = sp.sin(x) ** 300 + 1
    assert sp.trigsimp(e) == e


def test_tr8_leaves_a_power_with_too_many_factors():
    e = sp.sin(x) ** (10**9)
    assert TR8(e) == e
