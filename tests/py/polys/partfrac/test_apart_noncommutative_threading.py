"""Recursive apart calls retain xthreaded's iterable/raw-call distinction."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Piecewise((B,cond),(0,True))",
        "Piecewise((B/x,cond),(-1,True))",
        "Piecewise((B,cond),(0,True)).args[0]",
        "Eq(B/(x+1),0,evaluate=False)",
    ],
)
@pytest.mark.parametrize(
    "condition",
    [
        "Ne(x,0)",
        "Ne(p,1)",
        "Eq(x,0)",
        "Gt(x,1)",
        "And(Ne(x,0),Ne(p,1))",
        "x",
    ],
)
@pytest.mark.parametrize("full", [False, True])
def test_apart_noncommutative_threading(source, condition, full):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            p=module.Symbol("p", positive=True),
            B=module.Symbol("B", commutative=False),
        )
        try:
            ns["cond"] = eval(condition, ns)
            result = module.apart(eval(source, ns), ns["x"], full=full)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, condition, full)
