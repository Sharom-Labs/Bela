"""Native factories return real lexical functions, not snapshots of callback math."""

import importlib
import inspect

import pytest
from relational_display import assert_relational_display


def owner(root):
    return importlib.import_module(root + ".strategies.core")


@pytest.mark.parametrize("name", ["chain", "condition", "null_safe"])
def test_factory_signature(name):
    actual, reference = (getattr(owner(root), name) for root in ("sympy_bela", "sympy"))
    left, right = inspect.signature(actual), inspect.signature(reference)
    assert list(left.parameters) == list(right.parameters)
    assert [p.kind for p in left.parameters.values()] == [
        p.kind for p in right.parameters.values()
    ]


@pytest.mark.parametrize("result", [None, False, 0, [], [1], "text"])
def test_null_safe_identity(result):
    value = object()
    for root in ("sympy_bela", "sympy"):
        function = owner(root).null_safe(lambda ignored: result)
        assert function(value) is (value if result is None else result)


@pytest.mark.parametrize("count", [0, 1, 2, 5])
@pytest.mark.parametrize("failure", [None, 0, 1])
def test_chain_order(count, failure):
    def run(root):
        events = []

        def make(index):
            def rule(value):
                events.append((index, value))
                if failure == index:
                    raise RuntimeError(index)
                return value + index + 1

            return rule

        function = owner(root).chain(*(make(i) for i in range(count)))
        try:
            return function(10), events
        except RuntimeError as error:
            return str(error), events

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", ["chain", "condition", "null_safe"])
def test_callback_remains_live_after_factory(name):
    class Rule:
        def __init__(self):
            self.value = 1

        def __call__(self, expr):
            return expr + self.value

    for root in ("sympy_bela", "sympy"):
        rule = Rule()
        args = (lambda value: True, rule) if name == "condition" else (rule,)
        function = getattr(owner(root), name)(*args)
        assert function(2) == 3
        rule.value = 10
        assert function(2) == 12


@pytest.mark.parametrize("name", ["chain", "condition", "null_safe"])
def test_factory_does_not_validate_callback_early(name):
    for root in ("sympy_bela", "sympy"):
        args = (lambda value: True, 1) if name == "condition" else (1,)
        function = getattr(owner(root), name)(*args)
        with pytest.raises(TypeError):
            function(2)


def test_empty_chain_preserves_mutable_identity():
    value = []
    assert owner("sympy_bela").chain()(value) is value


@pytest.mark.parametrize("name", ["chain", "condition", "null_safe"])
def test_callback_exception_identity(name):
    for root in ("sympy_bela", "sympy"):
        error = RuntimeError("callback sentinel")

        def rule(expr, error=error):
            raise error

        args = (lambda expr: True, rule) if name == "condition" else (rule,)
        function = getattr(owner(root), name)(*args)
        with pytest.raises(RuntimeError) as caught:
            function(object())
        assert caught.value is error


def test_condition_symbolic_truth_error():
    def run(root):
        lib = importlib.import_module(
            "sympy_bela.sympy" if root == "sympy_bela" else root
        )
        function = owner(root).condition(lambda expr: expr > 0, lambda expr: expr + 1)
        with pytest.raises(TypeError) as caught:
            function(lib.Symbol("x"))
        return str(caught.value)

    assert_relational_display(run("sympy_bela"), run("sympy"))
