"""#30680: zero LCMs terminate before dividing by gcd(0, 0)."""

import pytest
from sympy_bela.sympy import QQ, ZZ, Poly, symbols
from sympy_bela.sympy.polys.euclidtools import (
    dmp_ff_lcm,
    dmp_lcm,
    dmp_rr_lcm,
    dup_ff_lcm,
    dup_lcm,
    dup_rr_lcm,
)
from sympy_bela.sympy.polys.rings import ring


@pytest.mark.parametrize("domain", [ZZ, QQ])
def test_sparse_and_expression_zero_lcm(domain):
    r, x = ring("x", domain)
    for other in [r.zero, x + 1]:
        assert r.zero.lcm(other) == r.zero
        assert other.lcm(r.zero) == r.zero
    x = symbols("x")
    zero = Poly(0, x, domain=domain)
    assert zero.lcm(zero) == zero
    assert zero.lcm(Poly(x + 1, x, domain=domain)) == zero


@pytest.mark.parametrize("domain", [ZZ, QQ])
def test_dense_zero_lcm(domain):
    assert dup_lcm([], [], domain) == []
    assert dup_lcm([], [domain.one, domain.one], domain) == []
    assert dup_lcm([domain.one, domain.one], [], domain) == []
    assert dmp_lcm([[]], [[]], 1, domain) == [[]]
    assert dmp_lcm([[]], [[domain.one], []], 1, domain) == [[]]
    assert dmp_lcm([[domain.one], []], [[]], 1, domain) == [[]]


def test_explicit_ring_and_field_algorithms_remain_distinct():
    f, g = [QQ(2), QQ(0)], [QQ(4), QQ(0)]
    assert dup_rr_lcm(f, g, QQ) == [QQ(4), QQ(0)]
    assert dup_ff_lcm(f, g, QQ) == [QQ(1), QQ(0)]
    assert dmp_rr_lcm([[QQ(2)], []], [[QQ(4)], []], 1, QQ) == [[QQ(4)], []]
    assert dmp_ff_lcm([[QQ(2)], []], [[QQ(4)], []], 1, QQ) == [[QQ(1)], []]


def test_zero_lcm_rejects_different_parent_rings():
    r, _ = ring("x", QQ)
    s, _ = ring("x", ZZ)
    with pytest.raises(ValueError, match="self and f must have the same ring"):
        r.zero.lcm(s.zero)
