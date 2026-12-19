"""TupleParametersBase declares commutativity independently of parameters."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "hyper([B],[],x)",
        "hyper([],[],B)",
        "meijerg([B],[],[0],[],x)",
        "meijerg([Rational(1,2)],[],[0],[],B)",
    ],
)
def test_hyper_commutativity(source):
    def outcome(module):
        ns = public(module)
        ns["B"] = module.Symbol("B", commutative=False)
        ns["C"] = module.Symbol("C", commutative=False)
        ns["x"] = module.Symbol("x")
        g = eval(source, ns)
        result = g * ns["C"] / g
        return module.srepr(result)

    assert outcome(sympy_bela) == outcome(sympy)
