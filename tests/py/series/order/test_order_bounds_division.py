"""Order.contains divides through the bounds operator before taking limits."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "AccumBounds(-x,x)",
        "AccumBounds(0,x)",
        "AccumBounds(x,oo)",
        "AccumBounds(-oo,oo)",
        "AccumBounds(-1,1)",
        "x",
        "x**2",
    ],
)
@pytest.mark.parametrize("power", [-1, 1, 2, 3])
def test_order_bounds_division(source, power):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x", positive=True)
        try:
            return "ok", module.O(ns["x"] ** power).contains(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, power)
