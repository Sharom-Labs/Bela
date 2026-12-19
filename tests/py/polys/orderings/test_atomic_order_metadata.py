"""Atomic projection uses live class metadata, never a cached MRO answer."""

import importlib

import pytest


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_atomic_projection_observes_changed_subclass_bases(package):
    orders = importlib.import_module(f"{package}.polys.orderings")
    rings = importlib.import_module(f"{package}.polys.rings")
    domains = importlib.import_module(f"{package}.polys.domains")

    class Changing(orders.LexOrder):
        pass

    parent, x, y = rings.ring("x,y", domains.ZZ, order=Changing())
    f = y**3 - x**2
    remainder = (x**3).rem(f)
    assert remainder.ring is parent
    assert remainder == x * y**3
    Changing.__bases__ = (orders.GradedLexOrder,)
    remainder = (x**3).rem(f)
    assert remainder.ring is parent
    assert remainder == x**3


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_atomic_projection_observes_changed_instance_class(package):
    orders = importlib.import_module(f"{package}.polys.orderings")
    rings = importlib.import_module(f"{package}.polys.rings")
    domains = importlib.import_module(f"{package}.polys.domains")
    order = orders.LexOrder()
    parent, x, y = rings.ring("x,y", domains.ZZ, order=order)
    f = y**3 - x**2
    remainder = (x**3).rem(f)
    assert remainder.ring is parent
    assert remainder == x * y**3
    order.__class__ = orders.GradedLexOrder
    remainder = (x**3).rem(f)
    assert remainder.ring is parent
    assert remainder == x**3
