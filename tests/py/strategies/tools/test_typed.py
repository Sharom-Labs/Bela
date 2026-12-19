"""Typed is a factory-time composition of live globals and retained switch."""

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.tools")


@pytest.mark.parametrize("value", [1, True, 1.5, "s", [], None])
def test_exact_builtin_types(value):
    for root in ("sympy_bela", "sympy"):
        first, second = object(), object()
        function = owner(root).typed(
            {
                int: lambda expr, first=first: first,
                bool: lambda expr, second=second: second,
            }
        )
        result = function(value)
        assert result is (
            second if type(value) is bool else first if type(value) is int else value
        )


@pytest.mark.parametrize("value", [300.125, [], {}, ([],), object(), bytearray(b"x")])
def test_shared_identity_fallback_never_copies(value):
    for root in ("sympy_bela", "sympy"):
        core = importlib.import_module(root + ".strategies.core")
        assert core.identity(value) is value
        assert owner(root).typed({})(value) is value


def test_retained_live_mapping_and_exact_subclasses():
    for root in ("sympy_bela", "sympy"):

        class Base:
            pass

        class Child(Base):
            pass

        first, second = object(), object()
        mapping = {Base: lambda expr, first=first: first}
        function = owner(root).typed(mapping)
        value = Child()
        assert function(value) is value
        mapping[Child] = lambda expr, second=second: second
        assert function(value) is second
        del mapping[Child]
        assert function(value) is value


def test_mapping_validation_is_deferred():
    messages = []
    for root in ("sympy_bela", "sympy"):
        function = owner(root).typed(None)
        with pytest.raises(AttributeError) as caught:
            function(object())
        messages.append(str(caught.value))
    assert messages[0] == messages[1]


@pytest.mark.parametrize(
    "args,kwargs",
    [((), {}), (({}, {}), {}), (({},), {"ruletypes": {}}), (({},), {"unexpected": 1})],
)
def test_binding_errors(args, kwargs):
    messages = []
    for root in ("sympy_bela", "sympy"):
        with pytest.raises(TypeError) as caught:
            owner(root).typed(*args, **kwargs)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]
