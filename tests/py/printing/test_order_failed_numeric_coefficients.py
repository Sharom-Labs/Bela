"""The order of a term whose coefficient has no value. SymPy treats it as an
unknown where its evaluation raises; its value in bela is NaN, which is last."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

LAST = {
    "fresnelc(nan)-1": "-1 + fresnelc(nan)",
    "fresnels(nan)+2": "2 + fresnels(nan)",
    "expand((E+3)/fresnels(nan))": "3/fresnels(nan) + E/fresnels(nan)",
}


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

    ours, theirs = run(sympy_bela), run(sympy)
    if expression in LAST:
        if printer == "str":
            assert ours == LAST[expression]
        else:
            assert sorted(ours.replace(" ", "").replace("+", "")) == sorted(
                theirs.replace(" ", "").replace("+", "")
            )
        return
    assert ours == theirs
