"""PR #28442: powers of two do not certify divisibility by odd factors."""

from fractions import Fraction

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("denominator", [6, 10, 12, 14, 18, 20, 100, 2 * 3**80])
def test_even_denominator_with_odd_factor_is_not_certified_integer(denominator):
    x = s.Symbol("x", integer=True)
    expr = (2 * x + 2 * x**3) * x / denominator
    assert expr.is_integer is None
    # Zero is an integer instance; other substitutions disprove universal
    # integrality. No SymPy 1.14 oracle, since its True is the bug.
    saw_fraction = False
    for point in range(-5, 6):
        value = Fraction((2 * point + 2 * point**3) * point, denominator)
        saw_fraction |= value.denominator != 1
        assert expr.subs(x, point).is_integer is (value.denominator == 1)
    assert saw_fraction


@pytest.mark.parametrize("denominator", [10, 12])
def test_even_symbol_power_does_not_cancel_odd_denominator_factor(denominator):
    x = s.Symbol("x", even=True)
    expr = x**2 / denominator
    assert expr.is_integer is None
    assert expr.subs(x, 2).is_integer is False
    assert expr.subs(x, 60).is_integer is True


@pytest.mark.parametrize("denominator", [2, 8, 2**128])
def test_power_of_two_denominator_retains_valid_inference(denominator):
    x = s.Symbol("x", integer=True)
    exponent = denominator.bit_length() - 1
    expr = (2 * x + 2 * x**3) ** exponent * x / denominator
    assert expr.is_integer is True
