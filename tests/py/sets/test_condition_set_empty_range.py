"""A `ConditionSet` over an empty `Range` is empty."""

from sympy_bela.sympy import ConditionSet, Range, S, Symbol


def test_empty_range():
    x = Symbol("x")
    assert ConditionSet(x, x > 1, Range(0)) is S.EmptySet
