"""Discrete selectors retain source integer distinctions and callbacks."""

import inspect

import pytest
import sympy
import sympy.concrete.expr_with_intlimits
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.concrete.expr_with_intlimits as _bela_sympy_concrete_expr_with_intlimits  # noqa: F401 - load the submodule


@pytest.mark.parametrize("name", ["Sum", "Product"])
def test_signatures(name):
    assert str(inspect.signature(getattr(sympy_bela, name).reverse_order)) == str(
        inspect.signature(getattr(sympy, name).reverse_order)
    )


def test_index_descriptor():
    assert str(inspect.signature(sympy_bela.Sum.index)) == str(
        inspect.signature(sympy.Sum.index)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize("name", ["Sum", "Product"])
def test_positions_and_bool(lib, name):
    x, y = lib.symbols("x y")
    ctor = getattr(lib, name)
    expr = ctor(x * y, (x, 1, 4), (y, 2, 6))
    assert expr.reverse_order(False) == expr.reverse_order(0)
    assert expr.reverse_order(True) == expr.reverse_order(1)
    assert expr.reverse_order(x) == expr.reverse_order(0)
    assert expr.reverse_order(0, 0) == expr.reverse_order(0)
    assert expr.reverse_order(-1, 100, 2**80) == expr
    assert expr.reverse_order(0, 1).reverse_order(0, 1) == expr


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_index_source_error_arguments(lib):
    x, z = lib.symbols("x z")
    expr = lib.Sum(x, (x, 0, 3))
    assert expr.index(x) == 0
    for query in (z, "x", lib.Integer(0), None):
        with pytest.raises(ValueError) as caught:
            expr.index(query)
        assert caught.value.args == (
            expr,
            "Number of instances of variable not equal to one",
        )
    repeated = lib.Sum(x, (x, 0, 3), (x, 0, 4))
    with pytest.raises(ValueError) as caught:
        repeated.index(x)
    assert caught.value.args[0] == repeated
