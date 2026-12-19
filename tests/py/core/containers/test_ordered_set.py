"""``sympy.core.containers.OrderedSet``: mutation, its owned mapping, views,
subclass results and ``remove`` (inherited from ``MutableSet``), against
SymPy."""

import importlib
import inspect

import pytest


def _ordered_set(library):
    return importlib.import_module(f"{library}.core.containers").OrderedSet


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_ordered_mutation_and_owned_mapping(library):
    from collections import OrderedDict

    cls = _ordered_set(library)
    owner = cls([3, 1, 3, 2])
    assert isinstance(owner.map, OrderedDict)
    assert list(owner) == [3, 1, 2]
    assert len(owner) == 3
    mapping = owner.map
    owner.add(4)
    owner.add(1)
    owner.update([5, 2, 6])
    assert mapping is owner.map
    assert list(mapping) == [3, 1, 2, 4, 5, 6]
    assert owner.pop(False) == 3
    assert owner.pop() == 6
    owner.discard(4)
    assert list(owner) == [1, 2, 5]
    assert repr(owner) == "OrderedSet([1, 2, 5])"
    assert list(owner.intersection([5, 1])) == [1, 5]
    assert list(owner.difference([1, 5])) == [2]
    owner.map = OrderedDict([(9, None)])
    assert list(owner) == [9]
    assert 9 in owner and 1 not in owner
    assert repr(cls()) == "OrderedSet()"


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_subclass_result_constructor_and_update_callback(library):
    cls = _ordered_set(library)
    events = []

    class Child(cls):
        def add(self, value):
            events.append(value)
            return super().add(value)

    owner = Child([1, 2, 3])
    owner.update([4, 5])
    assert events == [4, 5]
    assert type(owner.intersection([2, 4])) is Child
    assert type(owner.difference([2, 4])) is Child
    assert repr(owner) == "Child([1, 2, 3, 4, 5])"


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
def test_remove_membership_alias_and_exact_key_error(backend):
    cls = _ordered_set(backend)
    owner = cls([3, 1, 2])
    assert owner.remove(1) is None
    assert list(owner) == [3, 2]
    with pytest.raises(KeyError) as error:
        owner.remove("missing")
    assert error.value.args == ("missing",)
    assert list(owner) == [3, 2]


def test_remove_signature():
    reference = importlib.import_module("sympy.core.containers").OrderedSet.remove
    actual = importlib.import_module("sympy_bela.sympy.core.containers").OrderedSet.remove
    assert str(inspect.signature(actual)) == str(inspect.signature(reference))


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
def test_missing_key_is_retained_without_eager_repr(backend):
    cls = _ordered_set(backend)

    class Key:
        def __repr__(self):
            return "KEY"

    owner, key = cls(), Key()
    with pytest.raises(KeyError) as error:
        owner.remove(key)
    assert error.value.args[0] is key
