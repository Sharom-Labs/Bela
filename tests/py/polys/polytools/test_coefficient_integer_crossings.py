"""Polynomial integer crossings must retain full precision and protocols."""

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys.densearith import dmp_l1_norm, dup_add, dup_l1_norm

VALUES = [False, True, 0, 1, -1] + [
    sign * (2**bits + offset)
    for bits in (31, 32, 63, 64, 65, 127, 128, 255, 256, 511, 512, 1024, 4096)
    for offset in (-1, 0, 1)
    for sign in (-1, 1)
]


@pytest.mark.parametrize("value", VALUES)
def test_integer_coefficients_round_trip_across_domains_and_dense_algorithms(value):
    assert sympy_bela.ZZ(value) == value
    rational = sympy_bela.QQ(value)
    assert int(rational.numerator) == value
    assert int(rational.denominator) == 1
    assert int(sympy_bela.GF(101)(value)) == value % 101
    expected = 2 * abs(value)
    result = dup_l1_norm([value, 0, -value], sympy_bela.ZZ)
    assert type(result) is int
    assert result == expected
    assert dmp_l1_norm([[value, 0], [-value, 1]], 1, sympy_bela.ZZ) == expected + 1
    assert (dup_add([value], [1], sympy_bela.ZZ) or [0]) == [value + 1]
