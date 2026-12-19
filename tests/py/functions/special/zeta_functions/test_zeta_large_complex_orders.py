"""Hurwitz zeta reaches the same arbitrary-size complex integer powers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("parts", [(0, 1), (0, -1), (1, 1), (1, -1)])
@pytest.mark.parametrize("order", [12, 2**63 + 1, 2**64 + 1, 2**64 + 2])
@pytest.mark.parametrize("digits", [15, 30])
def test_zeta_large_complex_orders(parts, order, digits):
    def run(module):
        re, im = parts
        try:
            value = module.zeta(order, re + im * module.I)
            return "ok", module.srepr(value.evalf(digits))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (parts, order, digits)
