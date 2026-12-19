"""Power/product differentiation preserves Python arithmetic priority."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


@pytest.mark.parametrize(
    "source",
    [
        "exp(tan(oo))**x",
        "exp(tan(-oo))**x",
        "AccumBounds(0,oo)**x",
        "AccumBounds(1,oo)**x",
        "AccumBounds(-oo,oo)**x",
        "AccumBounds(1,2)**x",
        "x**AccumBounds(-1,1)",
        "x**AccumBounds(0,oo)",
        "Mul(tan(oo),x,evaluate=False)",
        "Mul(tan(oo),x**2,evaluate=False)",
        "Mul(AccumBounds(-1,1),x**2,evaluate=False)",
        "(x+1)**x",
        "x**x",
        'Float("1.25",30)**x',
    ],
)
@pytest.mark.parametrize("order", [1, 2, 3])
def test_derivative_operator_dispatch(source, order):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            result = module.diff(eval(source, ns), ns["x"], order)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == corrected(
        ("bounds.scalar-derivative", source, order), run(sympy)
    ), (source, order)
