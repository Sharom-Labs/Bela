"""Python-only compatibility dialect: debug callback, comparison and output order."""

import importlib
import io

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.core")


@pytest.mark.parametrize("name", [(), ("only",), ("first", "second"), 7, None])
def test_name_percent_formatting_is_not_fstring_formatting(name):
    def run(root):
        class Rule:
            __name__ = name

            def __call__(self, expr):
                return expr + 1

        output = io.StringIO()
        function = owner(root).debug(Rule(), output)
        try:
            result = function(3)
            return result, output.getvalue()
        except TypeError as error:
            return str(error), output.getvalue()

    assert run("sympy_bela") == run("sympy")


def test_unicode_surrogates_are_preserved_by_percent_formatting():
    outputs = []
    for root in ("sympy_bela", "sympy"):
        output = io.StringIO()

        def rule(expr):
            return expr + "\ud802"

        rule.__name__ = "rule\ud800"
        assert owner(root).debug(rule, output)("\ud801") == "\ud801\ud802"
        outputs.append(output.getvalue())
    assert outputs[0] == outputs[1]


def test_positional_keyword_forwarding_and_internal_name_collisions():
    def run(root):
        value, other, result = object(), object(), object()
        calls = []

        def rule(*args, **kwargs):
            calls.append((args, tuple(kwargs)))
            assert args[0] is value and args[1] is other
            assert kwargs["_captures"] is result
            return value

        function = owner(root).debug(rule, io.StringIO())
        assert (
            function(value, other, _captures=result, args=1, kwargs=2, expr=3) is value
        )
        assert calls == [((value, other), ("_captures", "args", "kwargs", "expr"))]

    run("sympy_bela")
    run("sympy")


@pytest.mark.parametrize("kwargs", [{}, {"expr": 3}])
def test_missing_positional_input_precedes_callback(kwargs):
    messages = []
    for root in ("sympy_bela", "sympy"):
        function = owner(root).debug(
            lambda **kw: pytest.fail("rule called"), io.StringIO()
        )
        with pytest.raises(IndexError) as caught:
            function(**kwargs)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]


def test_stdout_is_captured_only_when_file_is_none(monkeypatch):
    for root in ("sympy_bela", "sympy"):
        module = owner(root)
        first, second = io.StringIO(), io.StringIO()

        def rule(expr):
            return expr + 1

        with monkeypatch.context() as patch:
            patch.setattr(module, "stdout", first)
            function = module.debug(rule)
            patch.setattr(module, "stdout", second)
            assert function(3) == 4
            assert first.getvalue() == "Rule: rule\nIn:   3\nOut:  4\n\n"
            assert not second.getvalue()
            assert module.debug(rule, file=second)(3) == 4
            assert second.getvalue() == first.getvalue()


def test_missing_rule_name_is_checked_after_comparison():
    def run(root):
        class Rule:
            def __call__(self, expr):
                return expr + 1

        output = io.StringIO()
        function = owner(root).debug(Rule(), output)
        with pytest.raises(AttributeError) as caught:
            function(3)
        return str(caught.value), output.getvalue()

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ((), {}),
        ((None, None, None), {}),
        ((None,), {"rule": None}),
        ((None,), {"unexpected": None}),
    ],
)
def test_factory_binding_errors(args, kwargs):
    messages = []
    for root in ("sympy_bela", "sympy"):
        with pytest.raises(TypeError) as caught:
            owner(root).debug(*args, **kwargs)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]
