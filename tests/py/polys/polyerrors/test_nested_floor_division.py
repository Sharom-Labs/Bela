"""Nested parent dispatch uses exact reflected division, even for //."""

import pytest
from sympy_bela.sympy import ZZ
from sympy_bela.sympy.polys.polyerrors import ExactQuotientFailed
from sympy_bela.sympy.polys.rings import ring


def test_enclosing_ring_reflects_exact_division():
    r, x, y = ring("x y", ZZ)
    outer, t = ring("t", r)
    with pytest.raises(ExactQuotientFailed):
        (x + y) // (x * t + y * t)
    assert (x + y) // outer(x + y) == outer.one
    # Plain scalar reflection still uses ordinary polynomial quotient.
    assert 5 // x == r.zero
