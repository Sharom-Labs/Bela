"""Caught trial-substitution errors must not poison asymptotic fallback."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "expression", ["laguerre(x,1)", "x-laguerre(x,1)", "exp(1+laguerre(x,1))"]
)
@pytest.mark.parametrize("method", ["series", "aseries"])
def test_caught_substitution_errors(expression, method):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            value = eval(expression, ns)
            result = (
                value.series(ns["x"], module.oo, 4)
                if method == "series"
                else value.aseries(ns["x"], n=4)
            )
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert outcome(sympy_bela) == outcome(sympy)
