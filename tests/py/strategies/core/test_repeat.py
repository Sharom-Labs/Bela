"""First-changing and fixed-point rules use actual !=, not inverted equality."""

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.core")


@pytest.mark.parametrize("name", ["do_one", "exhaust"])
@pytest.mark.parametrize("value", [-9, -1, 0, 1, 2, 3, 8, 13])
def test_numeric_rules(name, value):
    def run(root):
        factory = getattr(owner(root), name)
        if name == "exhaust":
            return factory(lambda value: value // 2)(value)
        return factory(lambda value: value, lambda value: value + 1)(value)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", ["do_one", "exhaust"])
def test_equal_but_distinct_result_identity(name):
    class Item:
        def __ne__(self, other):
            return False

    for root in ("sympy_bela", "sympy"):
        original, result = Item(), Item()
        function = getattr(owner(root), name)(lambda expr, result=result: result)
        assert function(original) is (original if name == "do_one" else result)


@pytest.mark.parametrize("name", ["do_one", "exhaust"])
@pytest.mark.parametrize("result", [None, False, 0, [], {}])
def test_falsy_results_are_not_discarded(name, result):
    for root in ("sympy_bela", "sympy"):
        function = getattr(owner(root), name)(lambda expr: result)
        assert function(object()) is result


def test_empty_do_one_preserves_identity():
    item = object()
    assert owner("sympy_bela").do_one()(item) is item


@pytest.mark.parametrize("name", ["do_one", "exhaust"])
def test_deferred_invalid_callable(name):
    for root in ("sympy_bela", "sympy"):
        function = getattr(owner(root), name)(1)
        with pytest.raises(TypeError) as error:
            function(2)
        assert str(error.value) == "'int' object is not callable"


def test_do_one_stops_before_invalid_later_rule():
    for root in ("sympy_bela", "sympy"):
        assert owner(root).do_one(lambda value: value + 1, 1)(2) == 3


def test_exhaust_does_not_bound_repetition():
    for root in ("sympy_bela", "sympy"):
        assert owner(root).exhaust(lambda value: max(value - 1, 0))(1100) == 0
