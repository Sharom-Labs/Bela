"""ExprCondPair has its own simplify method despite not being an Expr."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("condition", ["2*x<x", "x<x+1", "Eq(2*x,2)", "x+1>x"])
@pytest.mark.parametrize("expression", ["(x**2-1)/(x-1)", "2*log(2)"])
def test_expr_cond_pair_simplify(expression, condition):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        pair = import_module(
            module.__name__ + ".functions.elementary.piecewise"
        ).ExprCondPair
        expr = pair(eval(expression, ns), eval(condition, ns))
        return module.srepr(module.simplify(expr))

    assert run(sympy_bela) == run(sympy), (expression, condition)


@pytest.mark.parametrize(
    "source",
    [
        "Piecewise((0,2*x<x),(-1,True))+1",
        "x*Piecewise((x,x<x+1),(0,True))",
        "Piecewise((0,x<x+1),(1,True))+x",
        "Piecewise((0,x+1>x),(1,True))+log(2)*x",
        "2-Piecewise((x,x),(2*log(2),True))",
        "Piecewise((Piecewise((p,Eq(p,x)),(x,True)),x),(x,True))-p",
    ],
)
def test_deep_piecewise_pair_simplification(source):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), p=module.Symbol("p", positive=True))
        return module.srepr(module.simplify(eval(source, ns)))

    assert run(sympy_bela) == run(sympy), source
