"""Powers with exponents beyond the size of a machine integer."""

import pytest
from sympy_bela.sympy import ZZ, binomial, factorial, rf
from sympy_bela.sympy.combinatorics import Permutation
from sympy_bela.sympy.polys.galoistools import gf_pow_mod


@pytest.mark.parametrize("n", [10**30, -(10**30), 2**63, 2**64 + 1, -(2**63) - 5])
def test_permutation_powers(n):
    p = Permutation([1, 2, 0, 4, 3, 5, 7, 8, 9, 10, 6])
    assert p**n == p ** (n % 30)


def test_powers_modulo_a_polynomial():
    assert gf_pow_mod([1, 0], 10**20, [1, 0, 1], 7, ZZ) == [1]
    assert gf_pow_mod([1, 0], 10**20 + 1, [1, 0, 1], 7, ZZ) == [1, 0]
    # The nonzero elements of GF(7**3) form a group of order 342.
    f, g = [1, 3], [1, 0, 0, 2]
    for n in (10**25, 7**30 + 4):
        assert gf_pow_mod(f, n, g, 7, ZZ) == gf_pow_mod(f, n % 342, g, 7, ZZ)


def test_binomials():
    huge = binomial(10**20, 10**10)
    assert huge.func is binomial
    assert binomial(10**20, 5000) == rf(10**20 - 4999, 5000) / factorial(5000)
    for n in (-1, -2, -7):
        for k in range(8):
            product = 1
            for i in range(k):
                product *= n - i
            assert binomial(n, k) == product / factorial(k)
