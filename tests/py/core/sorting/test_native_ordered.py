"""Conservative ordering preserves lazy evaluation and callback order."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_descriptor():
    assert str(inspect.signature(sympy_bela.ordered)) == str(
        inspect.signature(sympy.ordered)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_delayed_errors(lib):
    iterator = lib.ordered(0)
    with pytest.raises(TypeError):
        next(iterator)
    iterator = lib.ordered([1, 2], default=False)
    with pytest.raises(ValueError, match="keys must be provided"):
        next(iterator)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_secondary_key_only_on_reached_ties(lib):
    seen = []

    def first(x):
        seen.append(("first", x))
        return x // 10

    def second(x):
        seen.append(("second", x))
        return -x

    iterator = lib.ordered([1, 22, 21], [first, second], default=False)
    assert seen == []
    assert next(iterator) == 1
    assert seen == [("first", 1), ("first", 22), ("first", 21)]
    assert list(iterator) == [22, 21]
    assert seen[-2:] == [("second", 22), ("second", 21)]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_later_warning_is_delayed(lib):
    iterator = lib.ordered([1, 22, 21], lambda x: x // 10, default=False, warn=True)
    assert next(iterator) == 1
    with pytest.raises(ValueError, match=r"not enough keys to break ties: \[22, 21\]"):
        next(iterator)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_callback_exception_identity(lib):
    error = RuntimeError("key failed")

    def key(value):
        raise error

    iterator = lib.ordered([1], key)
    with pytest.raises(RuntimeError) as caught:
        next(iterator)
    assert caught.value is error


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_warning_with_unhashable_equal_values(lib):
    assert list(lib.ordered([[1], [1]], lambda x: 0, default=False, warn=True)) == [
        [1],
        [1],
    ]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_nodes_dictionary_and_derivative(lib):
    module = importlib.import_module(f"{lib.__name__}.core.sorting")
    x = lib.Symbol("x")
    assert module._nodes({"key": x + x**2}) == 7
    assert module._nodes(lib.Float("1.2")) == 0.5
    assert (
        module._nodes(lib.Derivative(lib.sin(x), (x, 12345678901234567890)))
        == 12345678901234567892
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_class_keys(lib):
    assert list(lib.ordered(["2", "1"], lib.Integer, default=False)) == ["1", "2"]
