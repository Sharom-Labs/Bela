"""Infinity retries numerical nonreal powers whose real-part sign is unknown."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "multiplier",
    [
        "(-1)**Rational(1,10**20)",
        "-(-1)**Rational(1,10**20)",
        "I",
        "1+I",
        "-1-I",
    ],
)
@pytest.mark.parametrize("operation", ["oo**u", "(-oo)**u", "limit(x**u,x,oo)"])
def test_infinity_nonreal_numerical_power(multiplier, operation):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["u"] = eval(multiplier, ns) * module.hermite(module.Rational(1, 10**20), 1)
        try:
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (multiplier, operation)


def test_limit_with_float_order_and_nonreal_exponent():
    def run(module):
        x = module.Symbol("x")
        return module.srepr(
            module.limit(x ** module.hermite(module.Float("1e-20"), -1), x, module.oo)
        )

    assert run(sympy_bela) == run(sympy)
