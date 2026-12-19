"""FiniteSet.compare follows hash globals, callbacks and raw subtraction."""

import importlib
import inspect

import pytest


def owner(root):
    return importlib.import_module(root + ".sets.sets")


def test_signature():
    actual, reference = (owner(root).FiniteSet.compare for root in ("sympy_bela", "sympy"))
    assert inspect.signature(actual) == inspect.signature(reference)


@pytest.mark.parametrize("values", [(1,), (1, 2), (-2, 5), (0, 1, 2)])
@pytest.mark.parametrize("other", [None, 1, 1.5, (1, 2)])
def test_canonical(values, other):
    def run(root):
        module = owner(root)
        obj = module.FiniteSet(*values)
        # Hash seeds are runtime state; compare uses each runtime's hashes.
        assert obj.compare(other) == hash(obj) - hash(other)
        assert obj.compare(obj) == 0

    run("sympy_bela")
    run("sympy")


@pytest.mark.parametrize("unhashable", [[], {}, set()])
def test_unhashable_other(unhashable):
    def run(root):
        with pytest.raises(TypeError) as error:
            owner(root).FiniteSet(1).compare(unhashable)
        return str(error.value)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), ([1, 2], {}), ([], {"other": 1}), ([1], {"unknown": 2})]
)
def test_binding(args, kwargs):
    def run(root):
        try:
            obj = owner(root).FiniteSet(1)
            result = obj.compare(*args, **kwargs)
            assert result == hash(obj) - hash(kwargs["other"])
            return type(result).__name__
        except TypeError as error:
            return type(error).__name__, str(error)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "left,right", [(2**100, -(2**100)), (-1, 0), (None, 1), (1, None)]
)
def test_builtin_hash_slots(left, right):
    def run(root):
        class Key:
            def __init__(self, value):
                self.value = value

            def __hash__(self):
                return self.value

        try:
            return owner(root).FiniteSet.compare(Key(left), Key(right))
        except TypeError as error:
            return type(error).__name__, str(error)

    assert run("sympy_bela") == run("sympy")
