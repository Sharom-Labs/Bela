"""Mul._eval_nseries uses operators for coefficient-times-power and summation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from bounds_operator_compositions import expected_composition
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "x/sin(oo)",
        "x/sin(-oo)",
        "sinh(x)*cos(oo)",
        "cos(oo)*sin(x)",
        "x*AccumBounds(-1,1)",
        "(x+1)/sin(oo)",
        "(x+1)*AccumBounds(0,oo)",
        "(x+1)*AccumBounds(-oo,0)",
    ],
)
@pytest.mark.parametrize("n", [1, 2, 4])
@pytest.mark.parametrize("method", ["series", "nseries"])
def test_mul_bounds_operator(source, n, method):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            result = getattr(eval(source, ns), method)(ns["x"], 0, n)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    spec = {"kind": "mul_bounds", "source": source, "n": n, "method": method}
    assert run(sympy_bela) == expected_composition(spec, run(sympy)), (source, n, method)
