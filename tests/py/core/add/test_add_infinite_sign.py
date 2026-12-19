"""Signed real infinity does not establish the sign of a complex sum."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("side", [1, -1])
@pytest.mark.parametrize("radicand_scale", [1, 2, 5])
def test_infinite_sign_with_imaginary_addend(side, radicand_scale):
    n = s.Symbol("n", negative=True)
    addend = 1 / s.sqrt(radicand_scale * n)
    assert addend.is_imaginary is True
    expr = side * s.oo + addend
    dominant = "is_extended_positive" if side == 1 else "is_extended_negative"
    assert getattr(expr, dominant) is not True  # query the sign first
    assert expr.is_extended_real is not True
    r = s.Symbol("r", real=True)
    assert getattr(side * s.oo + r, dominant) is True
