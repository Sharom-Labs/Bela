"""Exact inverse trig domain on the real hyperbolic cotangent branch."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("value", [-80, -8, 8, 80])
@pytest.mark.parametrize("inverse", [s.asin, s.acos])
def test_inverse_trig_of_real_coth_is_not_real(value, inverse):
    result = inverse(s.coth(value))
    assert result.is_extended_positive is False
    assert result.is_extended_real is False
    assert inverse(s.Rational(1, 2)).is_extended_real is True
