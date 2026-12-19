"""gcd_terms combines extracted factors with the residual using operators."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


@pytest.mark.parametrize(
    "left,right",
    [
        ("AccumBounds(-oo,0)", "AccumBounds(0,oo)"),
        ("AccumBounds(-4,4)", "AccumBounds(-2,2)"),
        ("AccumBounds(-1,0)", "AccumBounds(0,1)"),
        ("Integer(2)", "Integer(3)"),
        ('Float("1.25",30)', 'Float("2.5",30)'),
    ],
)
@pytest.mark.parametrize("common", ["x", "x**(-3)*x**AccumBounds(-1,1)"])
@pytest.mark.parametrize(
    "operation", ["factor_terms(f)", "gcd_terms(f)", "gcd_terms(list(f.args))"]
)
def test_gcd_terms_operator_dispatch(left, right, common, operation):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            ns["f"] = eval(f"Add(Mul({common},{left}),Mul({common},{right}))", ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == corrected(
        ("bounds.scalar-gcd", left, right, common, operation), run(sympy)
    ), (left, right, common, operation)
