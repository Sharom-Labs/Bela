"""One-level flattening preserves class, iterator and constructor protocols."""

# ruff: noqa: B023 -- callbacks finish synchronously within each differential iteration.

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.rl")


def error(function, *args, **kwargs):
    try:
        function(*args, **kwargs)
    except (TypeError, AttributeError) as exc:
        return type(exc).__name__, str(exc)
    pytest.fail("expected an exception")


@pytest.mark.parametrize("position", [0, 1, 2])
@pytest.mark.parametrize("children", [(), (1,), (1, 2)])
def test_splices_only_matching_classes_one_level(position, children):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):

        class Node:
            def __init__(self, *args):
                self.args = args

        class Derived(Node):
            pass

        nested = Node(7, 8)
        matching = Node(*children, nested)
        distinct = Derived(9)
        original = Node(*(tuple(range(position)) + (matching, distinct)))
        sentinel = object()

        def constructor(cls, *args):
            assert cls is Node
            assert args[-2] is nested
            assert args[-1] is distinct
            observations.append(args[:-2])
            return sentinel

        assert owner(root).flatten(original, new=constructor) is sentinel
    assert observations[0] == observations[1]


@pytest.mark.parametrize("kind", ["Basic", "Add", "Mul"])
def test_default_constructor_preserves_raw_nodes(kind):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        lib = importlib.import_module(root)
        cls = getattr(lib, kind)
        nested = lib.Basic.__new__(cls, lib.S(2), lib.S(3))
        original = lib.Basic.__new__(cls, lib.S.One, nested)
        result = owner(root).flatten(original)
        assert type(result) is cls
        observations.append(tuple(map(int, result.args)))
    assert observations[0] == observations[1] == (1, 2, 3)


@pytest.mark.parametrize("children", [None, 7])
def test_invalid_matching_children(children):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):

        class Node:
            def __init__(self, args):
                self.args = args

        observations.append(error(owner(root).flatten, Node((Node(children),))))
    assert observations[0] == observations[1]


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ((), {}),
        ((1, 2, 3), {}),
        ((1,), {"expr": 2}),
        ((1, 2), {"new": 3}),
        ((1,), {"wrong": 3}),
        ((None,), {}),
        ((None,), {"new": None}),
    ],
)
def test_binding_and_missing_attributes(args, kwargs):
    assert error(owner("sympy_bela.sympy").flatten, *args, **kwargs) == error(
        owner("sympy").flatten, *args, **kwargs
    )


def test_none_constructor_is_not_the_default():
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):

        class Node:
            args = ()

        observations.append(error(owner(root).flatten, Node(), new=None))
    assert observations[0] == observations[1]
