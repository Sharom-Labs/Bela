"""Merging an expansion point requires the Order to have one already."""

import pytest
from sympy_bela.sympy import O, S, Symbol


def test_variable_free_order_needs_an_existing_point_to_merge():
    order = O(S.Half**2)
    y = Symbol("y")
    assert order.as_expr_variables(None) == (S.One, ())
    assert order.as_expr_variables([]) == (S.One, ())
    with pytest.raises(IndexError, match="tuple index out of range"):
        order.as_expr_variables([(y, 0)])
