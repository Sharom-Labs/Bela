"""``_tsolve`` catches only NotImplementedError around ``bivariate_type``;
its PolynomialError (a generator that substitution changed, as
``atan2(y, 1/_x)``) leaves ``_tsolve`` and makes ``_solve`` give up."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "solve(tan(atan2(y, x)/x), x)",
    "solve(tan(2*atan2(y, x)/x), x)",
    "solve(tan(18446744073709551617*atan2(y, x)/x), x)",
    "solve(sin(atan2(y, x)/x), x)",
    "solve(atan2(y, x)/x, x)",
    "solve(tan(atan2(y, x)), x)",
    "solve(x*exp(x) - 1, x)",
    "solve(exp(x)/x - 2, x)",
]


@pytest.mark.parametrize("source", CASES)
def test_tsolve_bivariate(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__, str(e)

    expected = sympy_reference.expected_value(
        ("test_tsolve_bivariate", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == tuple(expected)
