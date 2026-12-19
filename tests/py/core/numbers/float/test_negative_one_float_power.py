"""NegativeOne uses Float(-1.0)'s default precision for Float powers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize(
    "power", ["0.0", "1.0", "2.0", "-1.0", "-2.0", "0.5", "0.1", "-0.5"]
)
@pytest.mark.parametrize("base", [-1, -2, 1, 2])
def test_negative_one_float_power(precision, power, base):
    def run(module):
        return module.srepr(module.Integer(base) ** module.Float(power, precision))

    assert run(sympy_bela) == run(sympy)
