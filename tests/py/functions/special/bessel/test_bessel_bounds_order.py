"""Negative-argument Bessel reconstruction uses reflected ** dispatch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["besselj", "besseli"])
@pytest.mark.parametrize(
    "order",
    ["AccumBounds(-1,1)", "AccumBounds(0,2)", "AccumBounds(1,3)", "x", "Rational(1,2)"],
)
@pytest.mark.parametrize("argument", ["-2", "-1", "-pi", "2"])
def test_bessel_bounds_order(function, order, argument):
    def run(module):
        env = public(module)
        env["x"] = module.Symbol("x")
        try:
            value = getattr(module, function)(eval(order, env), eval(argument, env))
            return "ok", module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (function, order, argument)
