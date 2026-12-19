"""Closed integer mapping transport must decline all callback-bearing data."""

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys.heuristicgcd import heugcd
from sympy_bela.sympy.polys.rings import ring


@pytest.mark.parametrize("coefficient", [1, 2**100])
def test_closed_integer_mapping_keeps_gcd_parent_identity(coefficient):
    parent, _x = ring("mapping_transport_closed", sympy_bela.ZZ)
    value = parent.dtype([((1,), coefficient), ((0,), coefficient)])
    gcd, left, right = heugcd(value, value)
    assert all(result.ring == parent for result in (gcd, left, right))
    assert gcd * left == value == gcd * right
