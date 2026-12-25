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

    if "ff(0,I)" in condition:
        # Integer facts about the order do not decide equality of the falling
        # factorial to an integer. Preserve the condition rather than select
        # a branch by assuming the value cannot be an integer.
        m = sympy_bela
        cond = eval(condition.removesuffix(")") + ", evaluate=False)", public(m))
        if operation.startswith("Piecewise"):
            expected = m.srepr(m.Piecewise((0, cond), (1, True), evaluate=False))
        else:
            branch = m.Piecewise((m.false, cond), (m.Symbol("x"), True), evaluate=False)
            expected = (
                m.pretty(branch, use_unicode=True)
                if operation.startswith("pretty")
                else m.srepr(branch)
            )
        assert run(m) == ("ok", expected)
    else:
        assert run(sympy_bela) == run(sympy), (condition, operation)
