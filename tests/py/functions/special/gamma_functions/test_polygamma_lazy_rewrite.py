"""Held polygamma must not construct an unused factorial of its order."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "polygamma(20000000000,x)",
        "polygamma(18446744073709551617,x)",
        "polygamma(20000000000,EulerGamma)",
        "polygamma(20000000000,-oo)",
        "polygamma(20000000000,I*oo)",
        "polygamma(20000000000,oo)",
        "polygamma(20000000000,0)",
        'nsimplify(polygamma(Float("2e10"),EulerGamma),rational=True)',
        'solve(polygamma(Float("2e10"),EulerGamma),x)',
        'limit(polygamma(Float("2e10",60),x),x,-oo,"+")',
        "polygamma(2,x)",
        "polygamma(2,3)",
        "polygamma(2,S.Half)",
        "polygamma(2,Rational(2,3))",
        "polygamma(2,-oo)",
    ],
)
def test_polygamma_lazy_rewrite(source):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert outcome(sympy_bela) == outcome(sympy)
