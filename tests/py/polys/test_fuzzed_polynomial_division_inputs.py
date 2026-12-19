"""Exception ordering for malformed inputs from the polynomial hunt."""

import pytest
from sympy_bela.sympy import QQ, ZZ
from sympy_bela.sympy.polys.euclidtools import dmp_zz_modular_resultant
from sympy_bela.sympy.polys.rings import ring


def test_quotient_checks_zero_before_an_invalid_monomial():
    _, x = ring("x", QQ)
    with pytest.raises(ZeroDivisionError, match="polynomial division"):
        (2 * x**3 + 6 * x + 1).quo_term(((-1,), 0))


@pytest.mark.parametrize("modulus", [-1, 1])
def test_hensel_lifting_checks_division_modulo_a_unit(modulus):
    r, x = ring("x", ZZ)
    factors = [x - 1, x - 2, x + 2, x + 1]
    with pytest.raises(ZeroDivisionError, match="polynomial division"):
        r.dup_zz_hensel_lift(modulus, x**4 - 1, factors, 4)
    assert r.dup_zz_hensel_lift(modulus, x**4 - 1, [x - 1], 3) == [r.zero]


@pytest.mark.parametrize(
    "f, g, expected",
    [([2], [0], 0), ([0], [2], 0), ([1, 0], [0, 0], 0), ([0, 1, 1], [1, -2], 2)],
)
def test_modular_resultant_ignores_leading_zero_coefficients(f, g, expected):
    assert dmp_zz_modular_resultant(f, g, 5, 0, ZZ) % 5 == expected
    assert dmp_zz_modular_resultant([2], [], 5, 0, ZZ) == 0
