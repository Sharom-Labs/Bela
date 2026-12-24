"""An exact result keeps the digits of a Float with more than 53 bits."""

import pytest

from sympy_bela.sympy import Float, Poly, Rational, prod, symbols

x = symbols("x")


@pytest.mark.parametrize("digits", [15, 23, 40, 60])
def test_eval_keeps_the_digits(digits):
    text = "0." + "1234567890987654321" * 4
    value = Poly(x + Rational(1, 2)).eval(Float(text, digits))
    assert abs(Rational(value) - Rational(text) - Rational(1, 2)) < Rational(1, 10 ** (digits - 2))


def test_a_value_beside_a_root():
    p = Poly(prod(x - k for k in range(1, 12)), x)
    beside = Rational(5) + Rational(1, 10**30)
    value = p.eval(Float(beside, 45))
    assert abs(Rational(value) / p.eval(beside) - 1) < Rational(1, 10**10)
