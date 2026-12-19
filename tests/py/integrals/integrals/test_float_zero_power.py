"""The elementary power-rule exponent shift uses numeric operator addition."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "power",
    [
        "Float('-0.0',5)",
        "Float('0.0',60)",
        "0",
        "1",
        "Float('-1.0')",
        "Float('1.0')",
        "Rational(1,2)",
    ],
)
@pytest.mark.parametrize("base", ["x", "2*x+1", "x-3"])
def test_float_zero_power_integral(power, base):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(f"integrate(({base})**({power}),x)", ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
