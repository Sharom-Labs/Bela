"""Boundary behavior from the pinned polynomial differential corpus."""

import pytest
from sympy_bela.sympy import EX, QQ, ZZ_I, Symbol, cyclotomic_poly
from sympy_bela.sympy.polys.rootoftools import ComplexRootOf, rootof


def test_base_domain_methods_use_the_supplied_operand():
    x = Symbol("x")
    a = EX(-x)
    assert QQ.abs(a) == abs(a)
    assert ZZ_I.imag(QQ(1, 2)) == ZZ_I.zero
    assert ZZ_I.real(a) is a


@pytest.mark.parametrize("index", [-(10**20), 10**20])
@pytest.mark.parametrize("constructor", [ComplexRootOf, rootof])
def test_root_index_bounds_use_exact_integers(constructor, index):
    x = Symbol("x")
    with pytest.raises(
        IndexError, match=rf"root index out of \[-1, 0\] range, got {index}"
    ):
        constructor(x, x, index)
    assert constructor(x, x, -1) == 0


def test_impossible_cyclotomic_order_is_rejected_without_allocating():
    x = Symbol("x")
    with pytest.raises(MemoryError):
        cyclotomic_poly(50 * 10**18, x)
    assert cyclotomic_poly(3, x) == x**2 + x + 1
