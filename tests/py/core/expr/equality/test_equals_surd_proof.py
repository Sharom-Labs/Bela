"""Numeric equals tries solving for integer-based powers before minpoly."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(2+(-1)**pi).equals(0)",
        "(1+(-1)**pi).equals(0)",
        "((-1)**pi-1).equals(0)",
        "(2**I+1).equals(0)",
        "(2**I-1).equals(0)",
        "(1+(-2)**pi).equals(0)",
        "(1+(-1)**sqrt(2)).equals(0)",
        "(sqrt(2)+I).equals(0)",
        "(sqrt(2)+sqrt(3)).equals(sqrt(5+2*sqrt(6)))",
        "sqrt(2).equals(sqrt(3))",
        "sqrt(2).equals(-sqrt(2))",
        "sqrt(2).equals(sqrt(8)/2)",
    ],
)
def test_equals_surd_proof(source):
    def run(module):
        try:
            return "ok", eval(source, public(module))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), source


@pytest.mark.parametrize("power", ["(-1)**pi", "(-1)**sqrt(2)", "2**I"])
@pytest.mark.parametrize("offset", [1, 2, -2])
def test_rref_surd_proof(power, offset):
    def run(module):
        ns = public(module)
        ns["offset"] = offset
        matrix = eval("Matrix(2,2,[" + power + ",-1,offset,1])", ns)
        result, pivots = matrix.rref()
        return module.srepr(result), pivots

    assert run(sympy_bela) == run(sympy)
