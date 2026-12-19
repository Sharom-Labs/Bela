"""A large integer power can have a modest floating-point result."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("precision", [30, 60])
@pytest.mark.parametrize(
    "base", ["1.00000000000000001", "0.99999999999999999", "-1.00000000000000001"]
)
@pytest.mark.parametrize(
    "exponent", [2**63 - 1, 2**63, 2**64 - 1, 2**64 + 1, -(2**64 + 1)]
)
def test_large_integer_power(base, precision, exponent):
    def run(module):
        value = module.Float(base, precision) ** module.Integer(exponent)
        return module.srepr(value)

    assert run(sympy_bela) == run(sympy)
