"""Sums with a quotient whose divisor cancels to a number far below its terms."""

import pytest
from sympy_bela.sympy import (
    Integral,
    N,
    PrecisionExhausted,
    Rational,
    Symbol,
    acoth,
    cos,
    cosh,
    coth,
    exp,
    integrate,
    log,
    pi,
    sin,
    sinh,
    sqrt,
    tanh,
)

W = Rational(8017, 63)
U = 3 * coth(W) - 2
TINY = exp(-2 * W)

# Each is a number of ordinary size.
QUOTIENTS = [
    TINY / (1 - U),
    TINY / (coth(W) - 1),
    TINY / (1 - tanh(W)),
    TINY**2 / (1 - U) ** 2,
    TINY / (sqrt(1 + TINY) - 1),
    TINY / log(1 + TINY),
    TINY / (cos(exp(-W)) - 1),
    exp(-W) / sqrt(coth(W) - 1),
    1 / ((1 - U**2) * sinh(W) ** 2),
    1 / ((1 - U**2) * cosh(W) ** 2),
]


@pytest.mark.parametrize("quotient", QUOTIENTS)
@pytest.mark.parametrize("other", [pi, 1000, -Rational(1, 7)])
def test_a_term_with_a_small_divisor_is_not_lost(quotient, other):
    # SymPy 1.14: 3.14159265358979 for pi + TINY/(1 - U), which is 2.97492598692313.
    right = N((other + quotient).evalf(60, maxn=3000), 15)
    assert abs((other + quotient).evalf(15) - right) < 1e-12 * abs(right)
    assert (
        abs((other + 2 * quotient + sin(1)).evalf(15) - (other + sin(1)).evalf(15))
        > 1e-3
    )


def test_more_digits_find_a_smaller_divisor():
    w = 1000
    e = pi + exp(-2 * w) / (coth(w) - 1)
    assert abs(e.evalf(15, maxn=2000) - (pi + Rational(1, 2)).evalf(15)) < 1e-12


@pytest.mark.parametrize("power", [1, Rational(1, 2)])
def test_a_divisor_below_maxn_does_not_lose_its_term(power):
    w = 1000
    e = pi + exp(-2 * power * w) / (coth(w) - 1) ** power
    assert e.evalf() == e
    with pytest.raises(PrecisionExhausted):
        e.evalf(strict=True)
    # coth(w)-1 = 2*exp(-2*w)/(1-exp(-2*w)); exp(-2000) is negligible here.
    assert abs(e.evalf(maxn=2000) - (pi + 2 ** (-Rational(power))).evalf()) < 1e-12


def test_a_divisor_that_is_zero_ends():
    zero = sqrt(2) * sqrt(3 + sqrt(8)) - sqrt(2) - 2
    assert abs((1 + zero).evalf() - 1) < 1e-12
    (1 + 1 / zero).evalf()


@pytest.mark.parametrize("power", [0, 1, 3])
def test_both_integrals_of_an_inverse_cotangent_are_found(power):
    x, a, b, c, d = (Symbol(s) for s in "xabcd")
    for argument in (1 - d - d * coth(a + b * x), c + d * coth(a + b * x)):
        assert not integrate(x**power * acoth(argument), x).has(Integral)
