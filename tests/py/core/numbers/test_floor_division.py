"""``//`` and ``divmod`` of exact numbers, against ``fractions.Fraction``."""

from decimal import Decimal
from fractions import Fraction

import pytest
from sympy_bela.sympy import Float, Integer, Rational

VALUES = [
    Fraction(p, q) for p in (-7, -4, -3, -1, 1, 3, 4, 7) for q in (1, 2, 3, 4)
]


def number(value):
    if value.denominator == 1:
        return Integer(value.numerator)
    return Rational(value.numerator, value.denominator)


@pytest.mark.parametrize("a", VALUES, ids=str)
def test_floor_division_is_the_floor(a):
    for b in VALUES:
        quotient, remainder = divmod(a, b)
        expected = number(Fraction(quotient)), number(remainder)
        assert number(a) // number(b) == expected[0], (a, b)
        assert tuple(divmod(number(a), number(b))) == expected, (a, b)
        assert number(a) % number(b) == expected[1], (a, b)


@pytest.mark.parametrize("left", [-3.5, Decimal("-3.5"), Rational(-7, 2)])
def test_a_left_side_keeps_its_fraction(left):
    assert left // Integer(1) == -4
    assert left // Integer(-1) == 3


def test_integers_on_the_left():
    assert 7 // Integer(-2) == -4
    assert True // Integer(1) == 1


def test_an_exact_quotient_of_floats():
    quotient, remainder = divmod(Float(-3), Float(0.5))
    assert quotient == -6
    assert float(remainder) == 0
