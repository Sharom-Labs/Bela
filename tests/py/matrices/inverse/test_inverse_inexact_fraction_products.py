"""Fraction-field cancellation order is observable after Float conversion."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("matrix_class", ["Matrix", "ImmutableMatrix"])
@pytest.mark.parametrize(
    "constant",
    [
        'Float("3.14159",5)',
        '-Float("3.14159",5)',
        'Float("3.14159")',
        'Float("3.14159",30)',
        'Float("0.5",5)',
        "Rational(22,7)",
    ],
)
@pytest.mark.parametrize("variable", ["x", "x+1"])
def test_inverse_inexact_fraction_products(matrix_class, constant, variable):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        source = (
            f"{matrix_class}([[1,{variable},1],[{variable},1,{constant}],"
            f"[1,Rational(2,3)/({variable}),1]])**-1"
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (matrix_class, constant, variable)
