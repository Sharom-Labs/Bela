"""Numeric shifts in recurrences use +, not the Add constructor."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "degree", ["Float('-0.0',5)", "Float('0.0',60)", "0", "1", "Rational(1,2)"]
)
@pytest.mark.parametrize(
    "expression",
    [
        "diff(besselj({n},x),x)",
        "diff(bessely({n},x),x)",
        "diff(besseli({n},x),x)",
        "diff(besselk({n},x),x)",
        "diff(hankel1({n},x),x)",
        "diff(hankel2({n},x),x)",
        "diff(jn({n},x),x)",
        "diff(yn({n},x),x)",
        "rf({n},-1)",
        "ff({n},-1)",
        "rf({n},1)",
        "ff({n},1)",
        "binomial({n},2)",
    ],
)
def test_float_zero_shifted_orders(degree, expression):
    source = expression.format(n=degree)

    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
