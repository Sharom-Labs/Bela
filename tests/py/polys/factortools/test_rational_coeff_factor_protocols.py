"""Rational-coefficient detection constructs Factors, rather than scanning Pows."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "nan",
        "oo",
        "-oo",
        "zoo",
        "I",
        "-I",
        "0",
        "1",
        "-1",
        "True",
        "False",
        "0.0",
        "1.0",
        "-1.0",
        "Float(0)",
        "Float(1)",
        "Float(-1)",
        'Float("0.5")',
        "Rational(-2,3)",
        "sqrt(2)*sqrt(3)",
    ],
)
def test_factors_numeric_protocols(source):
    def run(module):
        ns = public(module)
        factors_class = importlib.import_module(
            module.__name__ + ".core.exprtools"
        ).Factors
        try:
            result = factors_class(eval(source, ns))
            return "ok", [
                (module.srepr(k), module.srepr(v)) for k, v in result.factors.items()
            ]
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source


@pytest.mark.parametrize(
    "coefficients",
    [
        "[1,nan,1]",
        "[1,oo,1]",
        "[1,-oo,1]",
        "[1,zoo,1]",
        "[1,sqrt(2),1]",
        "[sqrt(2),nan,1]",
        "[2**Rational(1,3),nan,1]",
        "[nan,2**Rational(1,3),1]",
        "[1,2**Rational(1,2**64+1),sqrt(2)]",
    ],
)
def test_rational_coefficient_factor_detection(coefficients):
    def run(module):
        ns = public(module)
        x = module.Symbol("x")
        conversion = importlib.import_module(
            module.__name__ + ".polys.polytools"
        ).to_rational_coeffs
        try:
            polynomial = module.Poly.from_list(eval(coefficients, ns), x, domain="EX")
            return "ok", module.srepr(conversion(polynomial))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), coefficients
