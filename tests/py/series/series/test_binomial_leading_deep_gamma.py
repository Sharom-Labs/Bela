"""Binomial's leading-term gamma rewrite traverses its parameters too."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "expression",
    [
        "binomial(x,beta(1,p))",
        "binomial(x,beta(2,p))",
        "binomial(x,factorial(p))",
        "binomial(x,rf(p,p))",
        "binomial(x+beta(1,p),beta(2,p))",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "e.as_leading_term(x)",
        'limit(e,x,0,"+")',
        'limit(e,x,0,"-")',
        'limit(e,x,0,"+-")',
    ],
)
def test_binomial_leading_deep_gamma(expression, operation):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), p=module.Symbol("p", positive=True))
        ns["e"] = eval(expression, ns)
        return module.srepr(eval(operation, ns))

    assert run(sympy_bela) == run(sympy)
