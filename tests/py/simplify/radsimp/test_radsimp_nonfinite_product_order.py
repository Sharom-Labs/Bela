"""Unevaluated product reconstruction must trigger radsimp's final cleanup."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "x+x*zoo",
        "x-x*zoo",
        "zoo*x/c+x-E",
        "(zoo-1/x)*r",
        "sin(zoo*(x+2))",
        "tan(zoo*(x+2))",
        "cosh(zoo*x*(x+2))",
        "(zoo*x+1)*-oo",
        "zoo-1/(1+x)",
        "lowergamma(2,zoo*x+1)",
        "besselj(x,-oo*(x+2))",
        "(zoo*x)**(1/x+x)",
        "1/(1+sqrt(2))",
        "x/(sqrt(2)+sqrt(3))",
        "(x+1)/(x-1)",
    ],
)
@pytest.mark.parametrize("symbolic", [False, True])
def test_radsimp_nonfinite_product_order(source, symbolic):
    def run(module):
        ns = public(module)
        ns.update(zip(("x", "y"), module.symbols("x y")))
        ns.update(
            c=module.Symbol("c", complex=True, finite=True),
            r=module.Symbol("r", real=True),
        )
        try:
            return "ok", module.srepr(
                module.radsimp(eval(source, ns), symbolic=symbolic)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, symbolic)
