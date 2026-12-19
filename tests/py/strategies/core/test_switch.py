"""Live switch rules use source get/key/global/get-call/rule evaluation order."""

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.core")


@pytest.mark.parametrize(
    "name, parameters",
    [
        ("switch", ("key", "ruledict")),
        ("condition", ("cond", "rule")),
        ("null_safe", ("rule",)),
        ("exhaust", ("rule",)),
        ("chain", ()),
        ("do_one", ()),
    ],
)
def test_factory_binding_errors(name, parameters):
    cases = [((), {"unexpected": 1})]
    if parameters:
        values = (1,) * len(parameters)
        cases += [((), {}), (values + (1,), {}), (values, {parameters[0]: 1})]
        if len(parameters) > 1:
            cases.append(((1,), {}))
    for args, kwargs in cases:
        messages = []
        for root in ("sympy_bela", "sympy"):
            with pytest.raises(TypeError) as caught:
                getattr(owner(root), name)(*args, **kwargs)
            messages.append(str(caught.value))
        assert messages[0] == messages[1]


@pytest.mark.parametrize("value", [None, False, 0, [], {}, "text"])
def test_result_identity_and_live_mapping(value):
    for root in ("sympy_bela", "sympy"):
        original = object()
        mapping = {}
        function = owner(root).switch(lambda expr: "key", mapping)
        assert function(original) is original
        mapping["key"] = lambda expr: value
        assert function(original) is value
        del mapping["key"]
        assert function(original) is original


def test_live_dict_subclass_owner():
    for root in ("sympy_bela", "sympy"):
        mapping = importlib.import_module(root + ".series.gruntz").SubsSet()
        mapping[1] = lambda expr: expr + 1
        function = owner(root).switch(lambda expr: 1, mapping)
        assert function(3) == 4
        mapping[1] = lambda expr: expr * 2
        assert function(3) == 6
        del mapping[1]
        assert function(3) == 3
        assert not mapping


@pytest.mark.parametrize("key", [[], {}, set()])
def test_unhashable_selected_key(key):
    for root in ("sympy_bela", "sympy"):
        function = owner(root).switch(lambda expr: key, {})
        with pytest.raises(TypeError):
            function(object())


@pytest.mark.parametrize(
    "key, mapping", [(1, {}), (lambda expr: 1, 1), (lambda expr: 1, {1: None})]
)
def test_invalid_inputs_are_deferred(key, mapping):
    for root in ("sympy_bela", "sympy"):
        function = owner(root).switch(key, mapping)
        with pytest.raises((AttributeError, TypeError)):
            function(object())
