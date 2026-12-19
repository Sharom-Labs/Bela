"""dup_diff / dmp_integrate and the ring wrappers: non-positive orders are
no-ops."""

from sympy_bela.sympy import QQ, ZZ, ring
from sympy_bela.sympy.polys.densetools import dmp_integrate, dup_diff


def test_negative_orders_are_noops():
    f = (1, 2, 3)
    assert dup_diff(f, -1, ZZ) == f
    assert dup_diff(list(f), 1, ZZ) == [2, 2]
    g = [[[True, 2]], [[3]]]
    assert dmp_integrate(g, -1, 2, QQ) == g


def test_ring_wrappers_retain_polynomial_for_nonpositive_order():
    r, x, y = ring("x,y", QQ)
    f = x**2 * y + x * y**2
    assert r.dmp_diff(f, -1) == f
    assert r.dmp_integrate(f, -1) == f
    assert r.dmp_diff(f, 1) == 2 * x * y + y**2
