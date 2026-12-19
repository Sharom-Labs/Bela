"""Limit simplification keeps negative sum exponents factored through gcd."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("base", ["0.5", "0.25", "0.125"])
def test_limit_factored_exponent(base, sympy_reference):
    def run(module):
        x = module.Symbol("x")
        m = module.Symbol("m", integer=True, nonnegative=True)
        w = module.Symbol("w", nonzero=True)
        expression = module.coth(x) - 2 + module.Float(base) ** (m + w)
        return module.srepr(module.limit(expression, x, module.oo))

    expected = sympy_reference.expected_value(
        (
            "test_limit_factored_exponent",
            base,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected
