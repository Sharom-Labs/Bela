"""Matrix polynomial callers share coefficient-domain support for huge powers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Matrix(3,3,[0,0,-1,-1,0,0,x,exp(N),1]).inv()",
        "Matrix(3,3,[0,0,-1,-1,0,0,x,c**N,1]).inv()",
        'Matrix(2,2,[0,0,0,lowergamma(1,N)]).charpoly(Symbol("lamda")).as_expr()',
    ],
)
@pytest.mark.parametrize("N", [12, 2**31 + 1, 2**63 + 1, 2**64 + 1])
def test_independent_coefficient_powers(source, N):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), c=module.Symbol("c", nonzero=True), N=N)
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, N)
