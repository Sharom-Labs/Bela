"""Bounds coefficients participate in Add's Order absorption."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "AccumBounds(-x,x)",
        "AccumBounds(-1,1)",
        "AccumBounds(0,x)",
        "AccumBounds(-oo,oo)",
    ],
)
@pytest.mark.parametrize(
    "addition", ["Add(a,o)", "Add(a,o,o)", "Add(a+o,o)", "(a+o)+o"]
)
@pytest.mark.parametrize("power", [1, 3])
def test_order_bounds_coefficient(source, addition, power):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x", positive=True)
        ns.update(a=eval(source, ns), o=module.O(ns["x"] ** power))
        try:
            return "ok", module.srepr(eval(addition, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, addition, power)
