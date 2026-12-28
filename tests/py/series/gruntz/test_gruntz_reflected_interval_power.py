"""Gruntz rewrite uses reflected powers inside source-cacheit boundaries."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from support.adoptions.gruntz_adoptions import MISSING_CDIR


@pytest.mark.parametrize(
    "source",
    [
        "limit(x**sin(x),x,-oo)",
        "limit(x**sin(x),x,oo)",
        "limit((x+1)**cos(x),x,oo)",
        "limit((2*x)**sin(x),x,oo)",
        "limit(exp(x)**sin(x),x,oo)",
    ],
)
def test_gruntz_reflected_interval_power(source):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = outcome(sympy)
    if source in {"limit(x**sin(x),x,oo)", "limit((x+1)**cos(x),x,oo)"}:
        assert expected == ("err", "TypeError", MISSING_CDIR, repr((MISSING_CDIR,)))
        # The waves attain both signs infinitely often: no single limit.
        # See docs/known-differences/oscillatory-limits-raise-series-errors.md.
        unevaluated = True
    else:
        # Nor does an error about a relational say anything about the limit.
        unevaluated = expected[:2] == ("err", "AttributeError")
    if unevaluated:
        ns = public(sympy_bela)
        ns["x"] = sympy_bela.Symbol("x")
        expected = "ok", sympy_bela.srepr(eval(source.replace("limit(", "Limit(", 1), ns))
    assert outcome(sympy_bela) == expected
