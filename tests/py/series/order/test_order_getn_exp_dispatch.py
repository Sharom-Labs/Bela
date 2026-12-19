"""getn tests the Pow class, not generic exponential/base-exponent shape."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Order(exp(1/x),x).getn()",
        "Order(exp(1/x)/log(x),x).getn()",
        "Order(x**-2,x).getn()",
        "series(exp(x)/Integer(0)**(y/x),x,oo,2)",
        "series(exp(x)*zoo**(2/x),x,oo,3)",
    ],
)
def test_order_getn_exp_dispatch(source):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        try:
            value = eval(source, ns)
            return "ok", module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert outcome(sympy_bela) == outcome(sympy)
