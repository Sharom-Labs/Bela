"""Sinc grows along an unbounded imaginary argument."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("at", [-s.oo, s.oo])
@pytest.mark.parametrize("scale", [s.S.One, -s.Integer(2), s.EulerGamma])
def test_imaginary_sinc_limit(at, scale):
    x = s.Symbol("x")
    y = s.Symbol("y", real=True)
    f = s.sinc(s.I * scale * x)
    assert s.limit(f, x, at) == s.oo
    assert s.limit(y + f, x, at) == s.oo
    assert s.limit(s.sinc(scale * x), x, at) == 0
