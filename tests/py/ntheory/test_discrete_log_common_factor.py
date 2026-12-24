"""Discrete logarithms to every base, also one with a factor in common with the modulus."""

import pytest

from sympy_bela.sympy.ntheory import discrete_log
from sympy_bela.sympy.ntheory.factor_ import drm


@pytest.mark.parametrize("n", range(2, 37))
def test_against_all_powers(n):
    for b in range(n):
        first = {}
        for k in range(n + 6):
            first.setdefault(pow(b, k, n), k)
        for a in range(n):
            if a in first:
                assert discrete_log(n, a, b) == first[a], (n, a, b)
            else:
                with pytest.raises(ValueError, match="does not exist"):
                    discrete_log(n, a, b)


def test_a_large_modulus():
    n = 2**5 * 3**2 * 1000003
    assert pow(6, discrete_log(n, pow(6, 123456, n), 6), n) == pow(6, 123456, n)


@pytest.mark.parametrize("b", [2, 3, 10])
def test_digital_root(b):
    for n in range(500):
        value = n
        while value >= b:
            product = 1
            while value:
                value, digit = divmod(value, b)
                product *= digit
            value = product
        assert drm(n, b) == value
