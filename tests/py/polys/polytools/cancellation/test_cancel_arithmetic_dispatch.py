"""cancel reconstructs its quotient using arithmetic, not a bare Mul."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "bounds",
    [
        "AccumBounds(-2,2)",
        "AccumBounds(1,2)",
        "AccumBounds(-oo,oo)",
        "AccumBounds(-oo,1)",
        "AccumBounds(-1,oo)",
    ],
)
@pytest.mark.parametrize("denominator", ["pi", "-pi", "p", "r", "y"])
def test_cancel_interval_quotient(bounds, denominator):
    def run(module):
        ns = public(module)
        ns.update(
            p=module.Symbol("p", positive=True),
            r=module.Symbol("r", real=True),
            y=module.Symbol("y"),
        )
        e = eval(f"Mul({bounds},Pow({denominator},-1))", ns)
        return module.srepr(module.cancel(e))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("gens", [False, True])
@pytest.mark.parametrize(
    "expression",
    [
        "Mul(AccumBounds(-2,2),1/pi)",
        "Mul(AccumBounds(-2,2),x+1,1/pi)",
        "Mul(AccumBounds(-2,2),x+1,Pow(x*x-1,-1))",
        "Mul(AccumBounds(-2,2),x*x-1,Pow(x-1,-1))",
    ],
)
def test_cancel_interval_polynomial_paths(expression, gens):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x", positive=True)
        e = eval(expression, ns)
        return module.srepr(module.cancel(e, *([ns["x"]] if gens else [])))

    assert run(sympy_bela) == run(sympy)
