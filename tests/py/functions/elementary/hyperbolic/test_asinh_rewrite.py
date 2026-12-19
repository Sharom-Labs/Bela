"""Rewriting asinh to atanh preserves the principal value on the cuts."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("sign", [-1, 1])
@pytest.mark.parametrize("height", [1, 2])
def test_asinh_atanh_rewrite_on_imaginary_cut(sign, height):
    x = s.Symbol("x")
    rewritten = s.asinh(x).rewrite(s.atanh)
    assert rewritten.has(s.atanh)
    # At ±i the value is ±i*pi/2; at ±2i the additional real part is
    # ±log(2 + sqrt(3)). The old rewrite divided by zero at the former
    # and chose the opposite sign of the imaginary part at the latter.
    real = 0 if height == 1 else s.log(2 + s.sqrt(3))
    expected = sign * (real + s.I * s.pi / 2)
    actual = rewritten.subs(x, sign * height * s.I)
    assert abs((actual - expected).evalf(40)) < s.Float("1e-35")
