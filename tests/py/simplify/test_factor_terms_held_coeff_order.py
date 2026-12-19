"""Held coefficient products retain Mul._from_args's argument order."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "function", ["sin", "cos", "tan", "cot", "sec", "csc", "sinh", "cosh"]
)
@pytest.mark.parametrize("coeff,constant", [(1, 2), (1, 3), (2, 3)])
@pytest.mark.parametrize(
    "operation",
    [
        "factor_terms(e,sign=False)",
        "trigsimp(factor_terms(e,sign=False))",
        "simplify(e)",
    ],
)
def test_factor_terms_held_coeff_order(
    function, coeff, constant, operation, sympy_reference
):
    def run(module):
        ns = public(module)
        x = module.Symbol("x")
        ns["e"] = module.Mul(
            module.Rational(coeff, constant), ns[function](x) - constant, evaluate=False
        )
        result = eval(operation, ns)
        return str(result), str(result.args), module.srepr(result)

    expected = sympy_reference.expected_value(
        (
            "test_factor_terms_held_coeff_order",
            function,
            coeff,
            constant,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (function, coeff, constant, operation)
