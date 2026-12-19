"""Expr.series adjusts the received order with Rational(n, ngot)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "exponent",
    [
        "pi",
        "E",
        "GoldenRatio",
        "sqrt(2)",
        'Float("3.5")',
        "Rational(7,2)",
        "Integer(2)",
    ],
)
@pytest.mark.parametrize("source", ["x**a", "exp(x**a)", "1+x**a"])
@pytest.mark.parametrize("order", [0, 1, 2, 3, 4])
def test_requested_rational_order(exponent, source, order, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            ns["a"] = eval(exponent, ns)
            result = module.series(eval(source, ns), ns["x"], 0, order)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_requested_rational_order",
            exponent,
            source,
            order,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (exponent, source, order)
