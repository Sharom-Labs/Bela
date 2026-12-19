"""Shared relational set views, lazy conversion and runtime customization."""

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_finite_set_variable_conversion_occurs_for_each_equality(library):
    s = import_compat(library)

    class Variable:
        def _sympy_(self):
            return s.Symbol("z")

    result = s.FiniteSet(1, 2).as_relational(Variable())
    assert result == s.Or(s.Eq(s.Symbol("z"), 1), s.Eq(s.Symbol("z"), 2))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_product_set_children_use_real_overrides_in_order(library):
    s = import_compat(library)
    calls = []
    x, y = s.symbols("x y")

    class First(s.Interval):
        def as_relational(self, symbol):
            calls.append(("first", symbol))
            return s.Eq(symbol, 7)

    class Second(s.Interval):
        def as_relational(self, symbol):
            calls.append(("second", symbol))
            return s.Eq(symbol, 8)

    product = s.ProductSet(First(0, 1), Second(2, 3))
    assert product.as_relational(x, y) == s.And(s.Eq(x, 7), s.Eq(y, 8))
    assert calls == [("first", x), ("second", y)]
    calls.clear()
    with pytest.raises(ValueError, match="number of symbols"):
        product.as_relational(x)
    assert calls == []


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_interval_constructor_preserves_real_class_and_collapse_policy(library):
    s = import_compat(library)

    class Custom(s.Interval):
        pass

    interval = Custom(0, 2)
    assert type(interval) is Custom
    assert type(interval.func(*interval.args)) is Custom
    assert interval.contains(1) is s.S.true
    assert Custom(1, 1) == s.FiniteSet(1)
    assert Custom(2, 1) is s.S.EmptySet


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_child_override_exception_identity(library):
    s = import_compat(library)
    failure = RuntimeError("actual user failure")

    class Custom(s.Interval):
        def as_relational(self, symbol):
            raise failure

    product = s.ProductSet(Custom(0, 1), s.Interval(2, 3))
    with pytest.raises(RuntimeError) as caught:
        product.as_relational(*s.symbols("x y"))
    assert caught.value is failure


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_singleton_relations_do_not_convert_unused_arguments(library):
    s = import_compat(library)

    class Unused:
        def _sympy_(self):
            raise AssertionError("unused input must not be inspected")

    assert s.S.EmptySet.as_relational(Unused()) is s.S.false
    assert s.S.UniversalSet.as_relational(Unused()) is s.S.true


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_contains_set_result_is_usable_after_producer_lifetime(library):
    import gc
    import pickle

    s = import_compat(library)
    contains = s.Contains(s.Symbol("x"), s.Interval(0, 2), evaluate=False)
    result = contains.as_set()
    del contains
    gc.collect()
    assert result.contains(1) is s.S.true
    assert result.union(s.FiniteSet(3)) == s.Union(s.Interval(0, 2), s.FiniteSet(3))
    assert result.func(*result.args) == result
    assert pickle.loads(pickle.dumps(result)) == result
