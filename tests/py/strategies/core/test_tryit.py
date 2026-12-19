"""Python-dialect catch labels, native control flow, and retained exceptions."""

# ruff: noqa: B023 -- each callback is consumed synchronously in its loop iteration.

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.core")


@pytest.mark.parametrize(
    "labels",
    [None, 42, (), (ValueError, 3), ((ValueError,),), "bad", Exception, BaseException],
)
def test_success_does_not_validate_labels(labels):
    for root in ("sympy_bela", "sympy"):
        value, result = object(), object()
        calls = []

        def callback(expr):
            assert expr is value
            calls.append(expr)
            return result

        assert owner(root).tryit(callback, labels)(value) is result
        assert calls == [value]


@pytest.mark.parametrize(
    "error_type", [ValueError, KeyError, RuntimeError, KeyboardInterrupt, SystemExit]
)
@pytest.mark.parametrize(
    "labels",
    [Exception, BaseException, ValueError, LookupError, (), (LookupError, ValueError)],
)
def test_matches_and_unmatched_error_identity(error_type, labels):
    def run(root):
        value = object()
        error = error_type("retained")

        def callback(expr):
            assert expr is value
            raise error

        try:
            result = owner(root).tryit(callback, labels)(value)
        except BaseException as caught:  # noqa: BLE001 -- includes interrupt/exit labels.
            assert caught is error
            return "raised"
        assert result is value
        return "caught"

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "labels",
    [
        None,
        42,
        object(),
        "bad",
        (ValueError, 3),
        (3, ValueError),
        ((ValueError,),),
        (Exception, ()),
        [ValueError],
    ],
)
def test_invalid_labels_chain_the_original_exception(labels):
    def run(root):
        original = ValueError("original")
        cause = KeyError("cause")
        original.__cause__ = cause

        def callback(expr):
            raise original

        with pytest.raises(TypeError) as raised:
            owner(root).tryit(callback, labels)(object())
        error = raised.value
        assert error.__context__ is original
        assert original.__cause__ is cause
        assert error.__cause__ is None
        assert not error.__suppress_context__
        return str(error)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "expression",
    [
        "tryit()",
        "tryit(1)",
        "tryit(1, 2, 3)",
        "tryit(1, 2, rule=3)",
        "tryit(rule=1, unexpected=2)",
    ],
)
def test_factory_binding_errors(expression):
    def run(root):
        try:
            eval(expression, {"tryit": owner(root).tryit})
        except TypeError as error:
            return str(error)
        pytest.fail("expected TypeError")

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("callback", [None, 3, object()])
def test_noncallable_rule_errors_are_inside_the_catch(callback):
    for root in ("sympy_bela", "sympy"):
        value = object()
        assert owner(root).tryit(callback, TypeError)(value) is value


def test_nested_handlers_preserve_exception_state_and_groups():
    import sys

    for root in ("sympy_bela", "sympy"):
        outer = RuntimeError("outer")
        group = ExceptionGroup("group", [ValueError("child")])
        value = object()
        try:
            raise outer
        except RuntimeError:

            def callback(expr):
                assert sys.exception() is outer
                raise group

            assert owner(root).tryit(callback, ExceptionGroup)(value) is value
            assert sys.exception() is outer
        assert group.__context__ is outer
