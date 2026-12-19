"""Generic Function Taylor accumulation respects interval arithmetic."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from bounds_operator_compositions import expected_composition


@pytest.mark.parametrize("function", ["sin", "cos"])
@pytest.mark.parametrize("sign", [-1, 1])
@pytest.mark.parametrize("power", [1, 2])
@pytest.mark.parametrize("n", [2, 3, 4])
@pytest.mark.parametrize("method", ["nseries", "series"])
def test_function_interval_taylor(function, sign, power, n, method):
    def run(module):
        x = module.Symbol("x")
        e = getattr(module, function)(sign * module.oo / (1 + x) ** power)
        return module.srepr(getattr(e, method)(x, 0, n))

    spec = {
        "kind": "function_taylor",
        "function": function,
        "sign": sign,
        "power": power,
        "n": n,
        "method": method,
    }
    assert run(sympy_bela) == expected_composition(spec, run(sympy))
