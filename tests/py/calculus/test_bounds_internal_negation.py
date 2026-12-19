"""Internal negation must honor AccumBounds.__neg__, like the operator."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "bounds",
    [
        "AccumBounds(-oo,oo)",
        "AccumBounds(-1,1)",
        "AccumBounds(0,2)",
        "AccumBounds(-oo,1)",
    ],
)
@pytest.mark.parametrize(
    "source",
    [
        "_keep_coeff(-S.One,b)",
        "-(x-1+b)",
        "Mul(-1,x-1+b)",
        "tan(b-(x+1))",
        "cos(-(x+1+b))",
        "sin(-(x+1+b))",
    ],
)
def test_bounds_internal_negation(bounds, source):
    def run(module):
        env = public(module)
        env["x"] = module.Symbol("x")
        env["_keep_coeff"] = importlib.import_module(
            module.__name__ + ".core.mul"
        )._keep_coeff
        env["b"] = eval(bounds, env)
        return module.srepr(eval(source, env))

    assert run(sympy_bela) == run(sympy), (bounds, source)
