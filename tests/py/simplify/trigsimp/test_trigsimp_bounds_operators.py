"""Fu's operator spelling matters for nonfinite accumulation bounds."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


@pytest.mark.parametrize(
    "source",
    [
        "tan(x-oo)",
        "tan(x+oo)",
        "tan(r-oo)",
        "tan(r+oo)",
        "cot(x-oo)",
        "cot(x+oo)",
        "tan(x+1)",
        "sin(oo)*(sin(1)*x)",
        "sin(-oo)*(sin(1)*x)",
        "cos(oo)*(cos(1)*x)",
        "cos(-oo)*(cos(1)*x)",
        "AccumBounds(-1,1)*(x*sin(1))",
        "2*(sin(oo)*(x*sin(1)))",
    ],
)
@pytest.mark.parametrize("operation", ["matching", "fu", "TR12"])
def test_trigsimp_bounds_operators(source, operation):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), r=module.Symbol("r", real=True))
        try:
            value = eval(source, ns)
            if operation == "TR12":
                result = importlib.import_module(module.__name__ + ".simplify.fu").TR12(
                    value
                )
            else:
                result = module.trigsimp(value, method=operation)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == corrected(
        ("bounds.scalar-trig", source, operation), run(sympy)
    ), (source, operation)
