"""as_terms catches failed complex conversions instead of sorting as NaN."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "expression",
    [
        "fresnelc(nan)-1",
        "expand((E+3)/fresnels(nan))",
        "expand((pi+3)/fresnelc(nan))",
        "fresnels(nan)+2",
        "E*x+3*x",
        "nan",
        "zoo",
    ],
)
@pytest.mark.parametrize("printer", ["str", "srepr", "latex"])
def test_caught_coefficient_conversion(expression, printer):
    def run(module):
        ns = {
            name: getattr(module, name)
            for name in dir(module)
            if not name.startswith("_")
        }
        ns["x"] = module.Symbol("x")
        ns["str"] = str
        value = eval(expression, ns)
        return ns[printer](value)

    assert run(sympy_bela) == run(sympy)
