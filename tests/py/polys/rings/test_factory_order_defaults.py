"""Module singletons and definition-time factory defaults share identity."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
@pytest.mark.parametrize(
    "area,factory",
    [
        ("rings", "ring"),
        ("rings", "xring"),
        ("fields", "field"),
        ("fields", "xfield"),
    ],
)
def test_factory_default_is_module_singleton(package, area, factory):
    api = import_compat(package)
    module = importlib.import_module(f"{package}.polys.{area}")
    orders = importlib.import_module(f"{package}.polys.orderings")
    parent = getattr(module, factory)("order_default_x,order_default_y", api.ZZ)[0]
    assert parent.order is orders.lex is module.lex


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_inverse_module_singletons_share_the_original_forward_orders(package):
    orders = importlib.import_module(f"{package}.polys.orderings")
    for forward, inverse in [
        ("lex", "ilex"),
        ("grlex", "igrlex"),
        ("grevlex", "igrevlex"),
    ]:
        assert getattr(orders, inverse).O is getattr(orders, forward)
