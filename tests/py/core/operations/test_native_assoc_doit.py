"""Associative reconstruction uses evaluate=True and live child methods."""

import inspect

import pytest
import sympy
import sympy.core.operations
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.core.operations as _bela_sympy_core_operations  # noqa: F401 - load the submodule


def test_shared_descriptor():
    assert str(inspect.signature(sympy_bela.core.operations.AssocOp.doit)) == str(
        inspect.signature(sympy.core.operations.AssocOp.doit)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize("deep", [False, None, 0, True])
def test_forced_evaluation(lib, deep):
    x = lib.Symbol("x")
    expr = lib.Mul(x, 1, evaluate=False)
    assert expr.args == (x, lib.S.One)
    assert expr.doit(deep=deep, evaluate=False) == x
    assert lib.Add(x, -x, evaluate=False).doit(deep=deep) == 0


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_evaluation_context_does_not_disable_doit(lib):
    x = lib.Symbol("x")
    expr = lib.Mul(x, 1, evaluate=False)
    with lib.evaluate(False):
        assert expr.doit(deep=False) == x
