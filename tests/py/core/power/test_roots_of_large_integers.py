"""Roots of integers with tens of thousands of bits."""

import pytest
import sympy_bela.sympy as sp


@pytest.mark.parametrize("exponent", [sp.Rational(1, 2), sp.Rational(-2, 3)])
def test_small_factors_come_out_and_the_rest_stays(exponent):
    # A prime test of the rest would take minutes.
    rest = 10**20000 + 10**7001 + 17  # no factor below 2**15
    root = sp.Pow(sp.Integer(2**6 * rest), exponent)
    assert root == 2 ** (6 * exponent) * sp.Pow(sp.Integer(rest), exponent)
    assert root.has(sp.Integer(rest)) or root.has(sp.Integer(rest) ** 2)
