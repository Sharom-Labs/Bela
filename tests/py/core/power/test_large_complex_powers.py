"""Half-integer powers of a + b*I whose square root is a + b*I again."""

import math

import pytest

from sympy_bela.sympy import I, Pow, Rational, expand, im, re


@pytest.mark.parametrize("base", [3 + 4 * I, 3 - 4 * I, -3 + 4 * I, Rational(5, 36) - I / 3], ids=str)
@pytest.mark.parametrize("p", [-9, -5, -1, 1, 3, 7, 21])
def test_small_exponents(base, p):
    value = expand(base ** Rational(p, 2))
    assert expand(value**2) == expand(base**p)
    expected = complex(base) ** (p / 2)
    assert abs(complex(value) - expected) < 1e-9 * abs(expected)


@pytest.mark.parametrize("p", [2**33 + 1, -(2**33) - 1, 2**32 + 1, 2**65 + 1])
def test_an_exponent_past_the_size_limit_stays(p):
    power = (3 + 4 * I) ** Rational(p, 2)
    assert isinstance(power, Pow) and power.exp == Rational(p, 2)


def test_a_long_result_is_exact():
    value = (3 + 4 * I) ** Rational(2**16 + 1, 2)
    a, b = int(re(value)), int(im(value))
    assert a**2 + b**2 == 5 ** (2**16 + 1)
    # (2 + I)**k modulo a prime with a square root of -1
    prime, root = 10**9 + 9, pow(13, (10**9 + 8) // 4, 10**9 + 9)
    assert root**2 % prime == prime - 1
    assert (a + b * root) % prime == pow(2 + root, 2**16 + 1, prime)
    assert math.gcd(a, b) == 1
