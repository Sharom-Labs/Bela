"""One-node substitutions use implicit equality, not hashing or identity tests."""

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.rl")


@pytest.mark.parametrize("failure", ["equal", "truth"])
def test_exceptions_keep_identity(failure):
    for root in ("sympy_bela", "sympy"):
        error = RuntimeError("sentinel")

        class Truth:
            def __bool__(self, error=error):
                raise error

        class Input:
            def __eq__(self, other, error=error):
                if failure == "equal":
                    raise error
                return Truth()

        function = owner(root).subs(object(), object())
        with pytest.raises(RuntimeError) as caught:
            function(Input())
        assert caught.value is error


def test_unhashable_targets_and_live_mutation():
    for root in ("sympy_bela", "sympy"):
        target, replacement = [], {}
        function = owner(root).subs(target, replacement)
        value = []
        assert function(value) is replacement
        target.append(1)
        assert function(value) is value
        value.append(1)
        replacement["updated"] = True
        assert function(value) is replacement
        assert function(value)["updated"] is True


def test_nan_does_not_match_itself():
    for root in ("sympy_bela", "sympy"):
        value, replacement = float("nan"), object()
        assert owner(root).subs(value, replacement)(value) is value


@pytest.mark.parametrize("name", ["None", "False", "0", "[]", "{}"])
def test_falsy_replacements_are_not_dropped(name):
    for root in ("sympy_bela", "sympy"):
        replacement = {"None": None, "False": False, "0": 0, "[]": [], "{}": {}}[name]
        assert owner(root).subs(1, replacement)(True) is replacement


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ((), {}),
        ((1,), {}),
        ((1, 2, 3), {}),
        ((1, 2), {"a": 3}),
        ((1, 2), {"unexpected": 3}),
    ],
)
def test_exact_factory_binding_errors(args, kwargs):
    messages = []
    for root in ("sympy_bela", "sympy"):
        with pytest.raises(TypeError) as caught:
            owner(root).subs(*args, **kwargs)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]
