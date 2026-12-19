"""Gruntz normalization must preserve AccumBounds arithmetic dispatch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from support.adoptions.gruntz_adoptions import MISSING_CDIR


@pytest.mark.parametrize(
    "source",
    [
        "Mul(AccumBounds(-1,1),1/x).normal()",
        "Mul(AccumBounds(-1,1),1/(x+1)).normal()",
        "Mul(AccumBounds(-1,1),Rational(1,2)).normal()",
        "limit((x**cos(x))**(E*x),x,-oo)",
        "limit((x**cos(x))**(E*x),x,oo)",
        "limit(x**cos(x),x,oo)",
        "limit((1+1/x)**x,x,-oo)",
        "limit((1+1/x)**x,x,oo)",
    ],
)
def test_same_as_sympy(source):
    def run(module):
        ns = {
            name: getattr(module, name)
            for name in dir(module)
            if not name.startswith("_")
        }
        ns["x"] = module.Symbol("x", positive=True)
        try:
            return module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return (type(error).__name__, str(error))

    expected = run(sympy)
    if source == "limit(x**cos(x),x,oo)":
        assert expected == ("TypeError", MISSING_CDIR)
        # See docs/known-differences/oscillatory-limits-raise-series-errors.md.
        x = sympy_bela.Symbol("x", positive=True)
        expected = sympy_bela.srepr(sympy_bela.Limit(x**sympy_bela.cos(x), x, sympy_bela.oo))
    assert run(sympy_bela) == expected
