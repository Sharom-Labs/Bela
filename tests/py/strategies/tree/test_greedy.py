"""Greedy composition uses live factories and preserves source evaluation order."""

import importlib
import inspect

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.tree")


def test_signature_and_captured_default():
    actual, reference = (owner(root).greedy for root in ("sympy_bela", "sympy"))
    left, right = inspect.signature(actual), inspect.signature(reference)
    assert list(left.parameters) == list(right.parameters)
    assert [p.kind for p in left.parameters.values()] == [
        p.kind for p in right.parameters.values()
    ]


@pytest.mark.parametrize(
    "shape",
    [
        "leaf",
        "empty-sequence",
        "empty-choice",
        "sequence",
        "choice",
        "nested",
        "greedy",
    ],
)
@pytest.mark.parametrize("maximize", [False, True])
@pytest.mark.parametrize("custom_leaf", [False, True])
def test_rule_trees(shape, maximize, custom_leaf):
    def run(root):
        events = []

        def inc(value):
            events.append(("inc", value))
            return value + 1

        def dec(value):
            events.append(("dec", value))
            return value - 1

        def double(value):
            events.append(("double", value))
            return value * 2

        trees = {
            "leaf": inc,
            "empty-sequence": (),
            "empty-choice": [],
            "sequence": (inc, double),
            "choice": [inc, double],
            "nested": [inc, (dec, double)],
            "greedy": ([inc, double], dec),
        }
        kwargs = {"leaf": lambda rule: rule} if custom_leaf else {}
        objective = (lambda value: -value) if maximize else owner(root).identity
        rule = owner(root).greedy(trees[shape], objective, **kwargs)
        if shape == "empty-choice":
            with pytest.raises(ValueError) as raised:
                rule(4)
            return str(raised.value), events
        return rule(4), rule(1), events

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("kwargs", [{"unknown": 2}, {"join": {}}, {"leaf": None}])
def test_forwarded_keywords_and_errors(kwargs):
    def run(root):
        try:
            rule = owner(root).greedy(lambda value: value, **kwargs)
            return rule(3)
        except TypeError as error:
            return str(error)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "expression",
    ["greedy()", "greedy(1,2,3)", "greedy(1,tree=2)", "greedy(1,2,objective=3)"],
)
def test_factory_binding(expression):
    def run(root):
        with pytest.raises(TypeError) as raised:
            eval(expression, {"greedy": owner(root).greedy})
        return str(raised.value)

    assert run("sympy_bela") == run("sympy")


def test_tree_is_compiled_eagerly_and_custom_leaf_runs_only_at_construction():
    def run(root):
        events = []

        def inc(value):
            events.append(("inc", value))
            return value + 1

        def dec(value):
            events.append(("dec", value))
            return value - 1

        def leaf(rule):
            events.append(("leaf", rule.__name__))
            return lambda value: 10 * rule(value)

        tree = [inc, (dec, inc)]
        compiled = owner(root).greedy(tree, leaf=leaf)
        assert events == [("leaf", "inc"), ("leaf", "dec"), ("leaf", "inc")]
        tree[:] = [lambda value: -999]
        return compiled(2), events

    assert run("sympy_bela") == run("sympy")
