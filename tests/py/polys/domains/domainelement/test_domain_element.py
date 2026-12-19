"""The domain-element trait is state-free; subclasses supply their parent."""

import importlib
import pickle

import pytest
from compat_imports import import_compat


@pytest.fixture(params=["sympy", "sympy_bela"])
def library(request):
    return import_compat(request.param)


def trait(library):
    return importlib.import_module(
        f"{library.__name__}.polys.domains.domainelement"
    ).DomainElement


def test_trait_slots_and_abstract_method(library):
    cls = trait(library)
    obj = cls()
    with pytest.raises(NotImplementedError, match="^abstract method$"):
        obj.parent()
    with pytest.raises(NotImplementedError, match="^abstract method$"):
        cls.parent(None)


def test_trait_subclass_and_standard_domain_elements(library):
    cls = trait(library)

    class Element(cls):
        def __init__(self, parent):
            self.domain = parent

        def parent(self):
            return self.domain

    parent = object()
    element = Element(parent)
    assert element.parent() is parent
    x = library.Symbol("x")
    ring = library.ZZ.poly_ring(x)
    value = ring(x)
    assert isinstance(value, cls)
    assert value.parent() == ring


@pytest.mark.parametrize("protocol", range(2, pickle.HIGHEST_PROTOCOL + 1))
def test_trait_pickle(library, protocol):
    cls = trait(library)
    restored = pickle.loads(pickle.dumps(cls(), protocol))
    assert type(restored) is cls
