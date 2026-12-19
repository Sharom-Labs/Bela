"""Dot-product simplification also reaches inexact fraction identities."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("family", ["besselj", "bessely"])
@pytest.mark.parametrize("order", [1, 2, 2**64 - 1, 2**64 + 1, -(2**64 + 1)])
def test_dot_product_inexact_fraction_identity(family, order):
    def run(module):
        x = module.Symbol("x")
        value = getattr(module, family)(module.Integer(order), 1)
        matrix = module.Matrix([[0, x], [0, value]])
        try:
            return "ok", module.srepr(matrix.T * matrix)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (family, order)
