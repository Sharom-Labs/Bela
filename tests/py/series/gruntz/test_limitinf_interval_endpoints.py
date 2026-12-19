"""Gruntz compares interval endpoint leading terms before scalar dispatch."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "limitinf(AccumBounds(x,x+1),x)",
        "limitinf(AccumBounds(1/x,1/x+1/x**2),x)",
        "limitinf(AccumBounds(x,2*x),x)",
        "limitinf(AccumBounds(1/x,2/x),x)",
        "limitinf(AccumBounds(1,2),x)",
        "Min(x,1)._eval_nseries(x,3,None,1)",
        "Max(x,1)._eval_nseries(x,3,None,1)",
        "series(1/(AccumBounds(1,2)+x),x,0,3)",
    ],
)
def test_limitinf_interval_endpoints(source):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x", positive=True)
        ns["limitinf"] = importlib.import_module(
            module.__name__ + ".series.gruntz"
        ).limitinf
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = outcome(sympy)
    if source in {
        "Min(x,1)._eval_nseries(x,3,None,1)",
        "Max(x,1)._eval_nseries(x,3,None,1)",
    }:
        assert expected[:2] == ("err", "NotImplementedError")
        # x is positive; near zero the selected branches are x and 1.
        value = (
            sympy_bela.Symbol("x", positive=True)
            if source.startswith("Min")
            else sympy_bela.S.One
        )
        expected = ("ok", sympy_bela.srepr(value))
    assert outcome(sympy_bela) == expected
