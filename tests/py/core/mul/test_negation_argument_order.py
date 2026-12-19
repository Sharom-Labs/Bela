"""Mul.__neg__ keeps the stored argument order of unevaluated products."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "x/sin(oo)",
        "x/sin(-oo)",
        "x/cos(oo)",
        "x/tan(oo)",
        "Mul(y,x,evaluate=False)",
        "Mul(x,AccumBounds(-1,1),evaluate=False)",
        "Mul(y,x,z,evaluate=False)",
        "Mul(2,y,x,evaluate=False)",
        "Mul(-2,y,x,evaluate=False)",
        'Mul(Float("1.25"),y,x,evaluate=False)',
        'Mul(Float("-1.25"),y,x,evaluate=False)',
        "Mul(zoo,x,evaluate=False)",
        "Mul(x,zoo,evaluate=False)",
        "Mul(x,oo,evaluate=False)",
        "Mul(nan,x,evaluate=False)",
        "Mul(x,y)",
    ],
)
@pytest.mark.parametrize("operation", ["-f", "-(-f)", "-(-(-f))"])
def test_negation_argument_order(source, operation):
    def run(module):
        ns = public(module)
        ns.update(zip(("x", "y", "z"), module.symbols("x y z")))
        ns["f"] = eval(source, ns)
        result = eval(operation, ns)
        return module.srepr(result), tuple(module.srepr(a) for a in result.args)

    assert run(sympy_bela) == run(sympy), (source, operation)
