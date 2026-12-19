"""Identity predicates are summed twice, not reduced with any/all or bool."""

# ruff: noqa: B023 -- callbacks are consumed synchronously inside each differential iteration.

import importlib
from types import SimpleNamespace

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.rl")


def error(function, *args, **kwargs):
    try:
        function(*args, **kwargs)
    except (TypeError, ValueError, IndexError, AttributeError, NameError) as exc:
        return type(exc).__name__, str(exc)
    pytest.fail("expected an exception")


@pytest.mark.parametrize(
    "flags",
    [
        (),
        (0,),
        (1,),
        (0, 0),
        (1, 1),
        (0, 1, 0),
        (1, 0, 1),
        (-1, 1),
        (2, 0),
        (2, 0, 0),
        (0.5, 0.5),
    ],
)
def test_arithmetic_results_not_boolean_folds(flags):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        node = SimpleNamespace(args=tuple(range(len(flags))))
        calls = []
        constructors = []

        def predicate(value):
            calls.append(value)
            return flags[value]

        def constructor(cls, *args):
            assert cls is SimpleNamespace
            constructors.append(args)
            return args

        result = owner(root).rm_id(predicate, constructor)(node)
        observations.append(
            (result is node, None if result is node else result, calls, constructors)
        )
    assert observations[0] == observations[1]


@pytest.mark.parametrize("values", [(0, 1, 0, 2), (0, 0), (1, 2), ()])
def test_symbolic_raw_default(values):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        lib = importlib.import_module(root)
        node = lib.Basic(*map(lib.S, values))
        result = owner(root).rm_id(lambda value: value == 0)(node)
        observations.append((result is node, tuple(map(int, result.args))))
    assert observations[0] == observations[1]


@pytest.mark.parametrize("values", [(), (1,), (0,), (0, 1)])
def test_none_constructor_is_not_the_default(values):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        rule = owner(root).rm_id(lambda value: value == 0, new=None)
        node = SimpleNamespace(args=values)
        if 0 not in values:
            assert rule(node) is node
            observations.append("unchanged")
        else:
            observations.append(error(rule, node))
    assert observations[0] == observations[1]


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ((), {}),
        ((), {"new": None}),
        ((None, None, None), {}),
        ((None,), {"isid": None}),
        ((None, None), {"new": None}),
        ((None,), {"wrong": None}),
    ],
)
def test_factory_binding(args, kwargs):
    assert error(owner("sympy_bela.sympy").rm_id, *args, **kwargs) == error(
        owner("sympy").rm_id, *args, **kwargs
    )


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [((), {}), ((1, 2), {}), ((1,), {"expr": 2}), ((), {"wrong": 1})],
)
def test_rule_binding(args, kwargs):
    assert error(owner("sympy_bela.sympy").rm_id(None), *args, **kwargs) == error(
        owner("sympy").rm_id(None), *args, **kwargs
    )


def test_single_use_args_are_not_snapshotted():
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        node = SimpleNamespace(args=iter((0, 1, 2)))
        rule = owner(root).rm_id(lambda value: value == 0, lambda cls, *args: args)
        observations.append(rule(node))
    assert observations[0] == observations[1] == ()
