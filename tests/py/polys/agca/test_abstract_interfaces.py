"""Abstract agca base classes raise bare NotImplementedError; concrete
subclasses still dispatch."""

import importlib

import pytest
import sympy_bela.sympy as sympy_bela

IDEAL_METHODS = [
    "is_whole_ring",
    "is_zero",
    "is_prime",
    "is_maximal",
    "is_radical",
    "is_primary",
    "is_principal",
    "radical",
    "height",
    "depth",
]
MODULE_METHODS = [
    ("identity_hom", ()),
    ("is_zero", ()),
    ("is_submodule", (None,)),
    ("multiply_ideal", (None,)),
    ("quotient_module", (None,)),
    ("submodule", (None, 2, [3])),
]


@pytest.mark.parametrize(
    "owner,name,args",
    [("Ideal", name, ()) for name in IDEAL_METHODS]
    + [("Module", name, args) for name, args in MODULE_METHODS],
)
def test_bare_abstract_exception(owner, name, args):
    if owner == "Ideal":
        ideals = importlib.import_module("sympy_bela.sympy.polys.agca.ideals")
        receiver = ideals.Ideal(sympy_bela.QQ.old_poly_ring(sympy_bela.Symbol("x")))
        method = getattr(receiver, name)
    else:
        modules = importlib.import_module("sympy_bela.sympy.polys.agca.modules")
        method = getattr(modules.Module, name)
        args = (None, *args)
    with pytest.raises(NotImplementedError) as caught:
        method(*args)
    assert caught.value.args == ()


def test_abstract_ideal_reduce_element_returns_its_argument():
    ideals = importlib.import_module("sympy_bela.sympy.polys.agca.ideals")
    ideal = ideals.Ideal(sympy_bela.QQ.old_poly_ring(sympy_bela.Symbol("x")))
    sentinel = object()
    assert ideal.reduce_element(sentinel) is sentinel


def test_concrete_subclass_dispatch_still_works():
    modules = importlib.import_module("sympy_bela.sympy.polys.agca.modules")
    x = sympy_bela.Symbol("x")
    free = sympy_bela.QQ.old_poly_ring(x).free_module(2)
    assert not free.is_zero()
    sub = free.submodule([1, 0])
    assert free.is_submodule(sub)
    assert not sub.is_submodule(free)
    assert free.quotient_module(sub).contains([0, 1])
    with pytest.raises(NotImplementedError) as caught:
        modules.Module.submodule(free, [1, 0])
    assert caught.value.args == ()
