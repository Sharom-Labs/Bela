"""Canonical relational coefficients use Number's (0,1) split for zero."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "condition",
    [
        "Ne(2,ff(0,I))",
        "Eq(2,ff(0,I))",
        "Ne(0,ff(0,I))",
        "Eq(0,ff(0,I))",
        "Ne(3,rf(0,I))",
        "Eq(3,rf(0,I))",
        "Ne(0,cos(I))",
        "Eq(1,cos(I))",
        "Ne(2,f(x))",
        "Eq(2,f(x))",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "Piecewise((0,cond),(1,True))",
        "ITE(cond,False,x).rewrite(Piecewise)",
        "pretty(ITE(cond,False,x),use_unicode=True)",
    ],
)
def test_piecewise_zero_coefficient(condition, operation):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), f=module.Function("f"))
        try:
            ns["cond"] = eval(condition, ns)
            result = eval(operation, ns)
            return "ok", result if isinstance(result, str) else module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (condition, operation)
