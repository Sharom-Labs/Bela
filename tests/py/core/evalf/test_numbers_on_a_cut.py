"""N of functions on their cut, and numbers that evaluation leaves without digits."""

import cmath
import math

import pytest
from sympy_bela.sympy import Float, I, N, Rational, cos, exp, floor, log, pi, sin, sqrt

# Exactly -8, but written with an imaginary part.
CUBE = (1 - sqrt(3) * I) ** 3
SMALL = exp(-Rational(9, 10))


@pytest.mark.parametrize("digits", [15, 30])
@pytest.mark.parametrize(
    ("e", "value"),
    [
        (log(CUBE * SMALL), cmath.log(-8 * math.exp(-0.9))),
        (log(-1 + CUBE * SMALL), cmath.log(-1 - 8 * math.exp(-0.9))),
        (sqrt(-1 + CUBE * SMALL), cmath.sqrt(-1 - 8 * math.exp(-0.9))),
        (log((1 + I) ** 4 * SMALL - pi), cmath.log(-4 * math.exp(-0.9) - cmath.pi)),
    ],
)
def test_an_algebraic_number_times_a_real_one_lies_on_the_cut(e, value, digits):
    assert abs(complex(N(e, digits)) - value) < 1e-13
    assert abs(complex(e) - value) < 1e-13


def test_beside_the_cut_the_side_counts():
    above, below = log(-2 + I * exp(-300)), log(-2 - I * exp(-300))
    assert abs(complex(above) - (cmath.log(2) + cmath.pi * 1j)) < 1e-13
    assert abs(complex(below) - (cmath.log(2) - cmath.pi * 1j)) < 1e-13


def test_a_number_on_an_undecided_side_is_not_converted():
    zero = sin(1) ** 2 + cos(1) ** 2 - 1
    with pytest.raises(TypeError):
        complex(log(-2 + I * zero))


def test_calculations_go_on_with_a_number_without_digits():
    # The sum has a precision of one bit, and still the value 1.
    one = N((sqrt(2) + sqrt(3)) ** 2 - 5 - 2 * sqrt(6)) + 1
    assert one._prec == 1
    assert round(one) == one.round() == floor(one) == int(one) == 1
    assert float(one) == complex(one) == complex(one * 2) / 2 == 1
    assert complex(one + I) == 1 + 1j
    assert one.evalf().is_comparable
    assert abs(N(pi * one) - pi.evalf()) < 1e-13
    assert abs(N(exp(one)) - 2.75) < 0.1
    assert round(one * 100) == 128


def test_the_rounding_of_a_zero_is_converted():
    zero = sin(1) ** 2 + cos(1) ** 2 - 1
    assert abs(float(zero.evalf())) < 1e-30
    assert abs(complex((zero * I).evalf())) < 1e-30
    assert float(Float("4", 1)) == 4
