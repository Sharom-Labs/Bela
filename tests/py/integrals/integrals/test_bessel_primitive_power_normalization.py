"""Normalize newly split scalar powers before holding complex numbers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "order", ["I", "-I", "2*I", "I/2", "Rational(1,2)+I", "Rational(1,3)", "1", "2"]
)
@pytest.mark.parametrize("scale", [1, 2])
def test_besselj_primitive_power_normalization(order, scale, sympy_reference):
    def run(module):
        x = module.Symbol("x")
        nu = eval(order, public(module))
        result = module.integrate(module.besselj(nu, scale * x), x)
        return module.srepr(result)

    expected = sympy_reference.expected_value(
        (
            "test_besselj_primitive_power_normalization",
            order,
            scale,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (order, scale)
