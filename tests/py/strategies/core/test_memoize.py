"""The cache is an ordinary live dictionary; failures are never cached."""

import gc
import importlib
import weakref

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.core")


def cache_of(function):
    return function.__closure__[0].cell_contents


@pytest.mark.parametrize("kind", ["none", "false", "zero", "list", "dict", "object"])
def test_result_identity_and_falsy_values(kind):
    def run(root):
        result = {
            "none": None,
            "false": False,
            "zero": 0,
            "list": [],
            "dict": {},
            "object": object(),
        }[kind]
        calls = []

        def rule(expr):
            calls.append(expr)
            return result

        function = owner(root).memoize(rule)
        assert function(expr=3) is result
        assert function(3) is result
        assert calls == [3]
        assert cache_of(function)[3] is result

    run("sympy_bela")
    run("sympy")


def test_equal_numeric_keys_share_one_result():
    for root in ("sympy_bela", "sympy"):
        calls = []
        function = owner(root).memoize(
            lambda expr, calls=calls: calls.append(expr) or object()
        )
        result = function(True)
        assert function(1) is result
        assert function(1.0) is result
        assert len(calls) == len(cache_of(function)) == 1
        assert next(iter(cache_of(function))) is True


def test_nan_keys_keep_runtime_identity():
    for root in ("sympy_bela", "sympy"):
        calls = []
        function = owner(root).memoize(
            lambda expr, calls=calls: calls.append(expr) or object()
        )
        key = float("nan")
        result = function(key)
        assert function(key) is result
        assert function(float("nan")) is not result
        assert len(calls) == 2


def test_rule_failure_is_not_cached():
    def run(root):
        error, result = RuntimeError("rule failure"), object()
        calls = []

        def rule(expr):
            calls.append(expr)
            if len(calls) == 1:
                raise error
            return result

        function = owner(root).memoize(rule)
        with pytest.raises(RuntimeError) as caught:
            function(3)
        assert caught.value is error
        assert not cache_of(function)
        assert function(3) is result
        assert function(3) is result
        assert calls == [3, 3]

    run("sympy_bela")
    run("sympy")


@pytest.mark.parametrize("value", [[], {}, set()])
def test_unhashable_input_precedes_callback(value):
    messages = []
    for root in ("sympy_bela", "sympy"):
        function = owner(root).memoize(lambda expr: pytest.fail("rule called"))
        with pytest.raises(TypeError) as caught:
            function(value)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]


def test_cyclic_cached_results_remain_visible_to_gc():
    for root in ("sympy_bela", "sympy"):
        function = owner(root).memoize(lambda expr: [])
        result = function(3)
        result.append(function)
        reference = weakref.ref(function)
        del function, result
        gc.collect()
        assert reference() is None


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ((), {}),
        ((None, None), {}),
        ((None,), {"rule": None}),
        ((None,), {"unexpected": None}),
    ],
)
def test_binding_errors(args, kwargs):
    messages = []
    for root in ("sympy_bela", "sympy"):
        with pytest.raises(TypeError) as caught:
            owner(root).memoize(*args, **kwargs)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]
