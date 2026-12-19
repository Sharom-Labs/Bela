"""Limit reordering shares the source's argument and receiver protocols."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["reorder", "reorder_limit"])
def test_descriptor(name):
    owners = [
        importlib.import_module(
            f"{lib.__name__}.concrete.expr_with_intlimits"
        ).ExprWithIntLimits
        for lib in (sympy, sympy_bela)
    ]
    assert str(inspect.signature(getattr(owners[0], name))) == str(
        inspect.signature(getattr(owners[1], name))
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_bad_pair_and_callback_exception_identity(lib):
    owner = importlib.import_module(
        f"{lib.__name__}.concrete.expr_with_intlimits"
    ).ExprWithIntLimits
    bad = [0]
    with pytest.raises(ValueError) as caught:
        owner.reorder(object(), bad)
    assert caught.value.args == (bad, "Invalid number of arguments")


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_dependency_error(lib):
    module = importlib.import_module(f"{lib.__name__}.concrete.expr_with_intlimits")
    x, y = lib.symbols("x y")
    value = lib.Sum(x * y, (x, 1, y), (y, 1, 3))
    with pytest.raises(module.ReorderError) as caught:
        value.reorder_limit(0, 1)
    assert caught.value.args == (
        f"{value} could not be reordered: could not interchange the two limits specified.",
    )
