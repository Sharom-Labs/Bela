"""Mul._eval_power's final multiplication honors interval operator dispatch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(I*AccumBounds(-pi/2,pi/2))**2",
        "sqrt(1-(I*AccumBounds(-pi/2,pi/2))**2)",
        "assoc_legendre(2,1,I*AccumBounds(-pi/2,pi/2))",
        "assoc_legendre(2**x,1,atanh(zoo)).subs(x,1)",
        "Mul(-1,AccumBounds(0,1),Pow(1,2,evaluate=False))",
        "Mul(AccumBounds(-1,1),Pow(2,2,evaluate=False))",
        "(2*AccumBounds(-2,3)*I)**2",
        "(2*AccumBounds(-2,3)*I)**3",
    ],
)
def test_integer_mul_power_interval_dispatch(source):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert outcome(sympy_bela) == outcome(sympy)
