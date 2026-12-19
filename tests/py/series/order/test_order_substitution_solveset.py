"""Order substitutions use solveset and consume its first yielded solution."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Order(k**2,k).subs(k,exp(-x))",
        "Order(k**2,k).subs(k,1/x)",
        "Order(k**2,k).subs(k,x**x)",
        "Order(k**2,k).subs(k,exp(-x*log(x)))",
        "Order(k**2,k).subs(k,x**3+1)",
        "series((1+x**x)**2,x,oo,3)",
        "series(erf(x**x),x,oo,3)",
    ],
)
def test_order_substitution_solveset(source):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xk", module.symbols("x k")))
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert outcome(sympy_bela) == outcome(sympy)
