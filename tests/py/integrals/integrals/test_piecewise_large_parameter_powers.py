"""Inequality polynomial degrees concern x, not its parameter coefficients."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "assumptions",
    [
        "integer=True,nonnegative=True",
        "positive=True",
        "real=True",
    ],
)
@pytest.mark.parametrize("order", ["2**64+1", "2**63", "3", "-3"])
@pytest.mark.parametrize("relation", ["Ne", "Eq", "Lt", "Gt"])
def test_piecewise_large_parameter_powers(assumptions, order, relation):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), m=eval(f'Symbol("m",{assumptions})', ns))
        source = f"integrate(Piecewise((0,{relation}(x-1,m**({order}))),(1,True)),x)"
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (assumptions, order, relation)
