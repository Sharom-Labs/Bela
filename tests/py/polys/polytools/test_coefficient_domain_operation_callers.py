"""Huge coefficient generators remain independent through operation callers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good, plain_integral
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "integrate(exp(N)+x,x)",
        "integrate(exp_polar(N)*x,x)",
        "integrate(r**N-Piecewise((-6,Eq(q/z,sqrt(-2))),(exp(x),True)),x)",
        "integrate(Ei(x+N),x)",
        "simplify_logic(Ge(x*x,exp(N)))",
        "simplify(Eq(x*x,exp(N)))",
        "Matrix(2,2,[1,0,1,x**N])**-1",
        'Matrix(2,2,[0,1,hermite(Float("2e10",30),2),0]).inv()',
    ],
)
@pytest.mark.parametrize("N", [12, 2**64 + 1])
def test_coefficient_domain_operation_callers(source, N):
    def names(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            q=module.Symbol("q", rational=True),
            r=module.Symbol("r", real=True),
            z=module.Symbol("z"),
            N=N,
        )
        return ns

    def run(module):
        try:
            return "ok", module.srepr(eval(source, names(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    actual, expected = run(sympy_bela), run(sympy)
    integral = plain_integral(source, names(sympy_bela))
    if integral and actual != expected and expected[0] == "ok":
        assert_same_or_as_good(*integral, actual, expected)
    else:
        assert actual == expected, (source, N)
