"""Unknown Limit commutativity must not turn the series remainder into nan."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("coefficient", [1, 2, 3, -2])
def test_zero_power_log_series(coefficient):
    def run(module):
        x = module.Symbol("x")
        expression = module.Integer(0) ** module.log(module.Integer(coefficient) / x)
        try:
            return module.srepr(expression.nseries(x, 0, 3))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    assert run(sympy_bela) == run(sympy)
