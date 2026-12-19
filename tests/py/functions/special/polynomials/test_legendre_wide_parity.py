"""mpmath's near-zero degree parity check does not narrow to i64."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("degree", [2**63 + 1, -(2**63), 2**64 + 1, -(2**64)])
@pytest.mark.parametrize("argument", ["0", 'Float("1e-2000",80)'])
def test_legendre_wide_degree_near_zero(degree, argument):
    def run(module):
        x = eval(argument, {"Float": module.Float})
        expression = module.legendre(degree, x, evaluate=False)
        return module.srepr(expression.evalf(80))

    assert run(sympy_bela) == run(sympy)
