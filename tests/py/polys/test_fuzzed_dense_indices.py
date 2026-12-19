"""Dense coefficient-list index boundaries from the polynomial hunt."""

import pytest
from sympy_bela.sympy import GF, QQ, ZZ
from sympy_bela.sympy.polys.densearith import dmp_sub_term, dup_sub_term
from sympy_bela.sympy.polys.densebasic import dmp_swap
from sympy_bela.sympy.polys.factortools import dup_zz_cyclotomic_poly
from sympy_bela.sympy.polys.rings import ring


def test_negative_dense_term_exponent_with_and_without_a_coefficient():
    r, x = ring("x", ZZ)
    with pytest.raises(IndexError, match="list index out of range"):
        r.dup_add_term(x**2 - 1, 2, -1)
    with pytest.raises(IndexError, match="list index out of range"):
        dmp_sub_term([[1], [2]], [3], -(2**31), 1, ZZ)
    with pytest.raises(IndexError, match="list index out of range"):
        dup_sub_term([1, 2, 3], 3, -2, QQ)
    assert dup_sub_term((1, 2, 3), 0, -2, QQ) == (1, 2, 3)
    assert dmp_sub_term([[1], [2]], [], -2, 1, ZZ) == [[1], [2]]


def test_dense_variable_swap_checks_wide_positions_without_narrowing():
    f = [[[2], [1, 0]], []]
    with pytest.raises(IndexError):
        dmp_swap(f, 50 * 10**18, 2, 2, ZZ)
    assert dmp_swap(f, 2, 2, 2, ZZ) == f


def test_dense_cyclotomic_index_remains_positive_in_other_domains():
    with pytest.raises(IndexError):
        dup_zz_cyclotomic_poly(-1, GF(5))
