"""Tree application uses live source globals and ordered mapping protocols."""

import importlib
import inspect

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.tree")


def test_signature():
    actual, reference = (owner(root).treeapply for root in ("sympy_bela", "sympy"))
    left, right = inspect.signature(actual), inspect.signature(reference)
    assert list(left.parameters) == list(right.parameters)
    assert [p.kind for p in left.parameters.values()] == [
        p.kind for p in right.parameters.values()
    ]


@pytest.mark.parametrize(
    "tree", [17, [], (), [1, 2], (1, 2), [(3, 2), (4, 1)], ([1, 2], [3, 4])]
)
@pytest.mark.parametrize("custom_leaf", [False, True])
def test_numeric_trees(tree, custom_leaf):
    def run(root):
        join = {list: lambda *args: sum(args), tuple: lambda *args: 1 + sum(args)}
        kwargs = {"leaf": lambda x: x * 2} if custom_leaf else {}
        return owner(root).treeapply(tree, join, **kwargs)

    assert run("sympy_bela") == run("sympy")


def test_first_matching_class_wins():
    value = []
    for root in ("sympy_bela", "sympy"):
        assert (
            owner(root).treeapply(
                value, {object: lambda *x: "first", list: lambda *x: "second"}
            )
            == "first"
        )


def test_leaf_identity():
    value = object()
    assert owner("sympy_bela").treeapply(value, {}) is value


def test_cycle_has_recursion_guard():
    value = []
    value.append(value)
    with pytest.raises(RecursionError):
        owner("sympy_bela").treeapply(value, {list: lambda *args: args})
