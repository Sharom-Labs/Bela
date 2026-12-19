"""Sorting is a live closure/constructor protocol, not an eager tree rewrite."""

# ruff: noqa: B023 -- each callback is consumed synchronously in its loop iteration.

import importlib
from types import SimpleNamespace

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.rl")


def error(function, *args, **kwargs):
    try:
        function(*args, **kwargs)
    except (TypeError, NameError, AttributeError, ValueError) as exc:
        return type(exc).__name__, str(exc)
    pytest.fail("expected an exception")


@pytest.mark.parametrize("values", [(), (1,), (3, 1, 2, 1), (-3, 0, 2)])
@pytest.mark.parametrize("key_kind", ["none", "negative", "constant"])
def test_order_and_stability(values, key_kind):
    outputs = []
    for root in ("sympy_bela.sympy", "sympy"):
        calls = []
        keys = {
            "none": None,
            "negative": lambda value: calls.append(value) or -value,
            "constant": lambda value: calls.append(value) or 0,
        }
        node = SimpleNamespace(args=values)
        sentinel = object()

        def constructor(cls, *args):
            assert cls is SimpleNamespace
            outputs.append((args, tuple(calls)))
            return sentinel

        assert owner(root).sort(keys[key_kind], constructor)(node) is sentinel
    assert outputs[0] == outputs[1]


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ((), {}),
        ((), {"new": None}),
        ((None, None, None), {}),
        ((None,), {"key": None}),
        ((None, None), {"new": None}),
        ((None,), {"wrong": None}),
    ],
)
def test_factory_binding(args, kwargs):
    assert error(owner("sympy_bela.sympy").sort, *args, **kwargs) == error(
        owner("sympy").sort, *args, **kwargs
    )


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [((), {}), ((1, 2), {}), ((1,), {"expr": 2}), ((), {"wrong": 1})],
)
def test_rule_binding(args, kwargs):
    assert error(owner("sympy_bela.sympy").sort(None), *args, **kwargs) == error(
        owner("sympy").sort(None), *args, **kwargs
    )


def test_none_constructor_is_not_the_default():
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        calls = []
        rule = owner(root).sort(lambda value: calls.append(value) or value, new=None)
        observations.append((calls, error(rule, SimpleNamespace(args=(2, 1)))))
    assert observations[0] == observations[1]


def test_default_constructor_does_not_canonicalize_addition():
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        lib = importlib.import_module(root)
        node = lib.Add(lib.S(3), lib.S(1), evaluate=False)
        result = owner(root).sort(int)(node)
        assert type(result) is lib.Add
        observations.append(tuple(map(int, result.args)))
    assert observations[0] == observations[1] == (1, 3)


def test_noncallable_key_is_only_rejected_when_used():
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        rule = owner(root).sort(7, lambda cls, *args: args)
        assert rule(SimpleNamespace(args=())) == ()
        observations.append(error(rule, SimpleNamespace(args=(1,))))
    assert observations[0] == observations[1]
