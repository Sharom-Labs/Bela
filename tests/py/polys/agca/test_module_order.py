"""``ModuleOrder`` (``polys.agca.modules``) against SymPy."""

import importlib
import pickle

import pytest
from compat_imports import import_compat


def ordering(modules):
    return importlib.import_module(modules.__name__.split(".")[0] + ".polys.orderings")


@pytest.fixture(params=["sympy", "sympy_bela"])
def modules(request):
    return importlib.import_module(request.param + ".polys.agca.modules")


def test_general_state_and_product_inheritance(modules):
    order = modules.ModuleOrder(ordering(modules).lex, ordering(modules).grlex, True)
    assert isinstance(order, modules.ProductOrder)
    assert order.args == (
        (ordering(modules).grlex, modules._subs1),
        (ordering(modules).lex, modules._subs0),
    )
    assert order((2, 3, 4)) == ((7, (3, 4)), 2)
    assert order.is_global is True
    assert order == modules.ModuleOrder(
        ordering(modules).lex, ordering(modules).grlex, True
    )
    assert order != modules.ModuleOrder(
        ordering(modules).lex, ordering(modules).grlex, False
    )
    assert repr(order) == "ModuleOrder(GradedLexOrder(), LexOrder())"
    assert str(order) == "ModuleOrder(grlex, lex)"


def test_selectors_are_source_lambdas_and_keep_raw_indexing(modules):
    class Probe:
        def __getitem__(self, key):
            return key

    assert modules._subs0(Probe()) == 0
    assert modules._subs1(Probe()) == slice(1, None)
    with pytest.raises(IndexError):
        modules._subs0(())
    assert modules._subs1(()) == ()
    with pytest.raises(pickle.PicklingError):
        pickle.dumps(
            modules.ModuleOrder(ordering(modules).lex, ordering(modules).grlex, True)
        )


def test_actual_subclass_and_engine_result_use_public_class(modules):
    class Child(modules.ModuleOrder):
        pass

    order = Child(ordering(modules).lex, ordering(modules).grlex, True)
    assert type(order) is Child
    library = import_compat(modules.__name__.split(".")[0])
    x = library.Symbol("x")
    parent = library.QQ.old_poly_ring(x).free_module(2)
    result = parent.submodule([1, 0]).order
    assert type(result) is modules.ModuleOrder
    assert isinstance(result, modules.ProductOrder)
    assert result((1, 2)) == ((2, (-2,)), 1)
