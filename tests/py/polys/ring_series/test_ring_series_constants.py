"""Master #28283/#30100/#30103: even-function zero terms are one."""

import pytest
from sympy_bela.sympy import EX, QQ, cos, cosh, sin, sinh, symbols
from sympy_bela.sympy.polys.puiseux import puiseux_ring
from sympy_bela.sympy.polys.ring_series import (
    rs_cos,
    rs_cos_sin,
    rs_cosh,
    rs_cosh_sinh,
    rs_sin,
    rs_sinh,
)
from sympy_bela.sympy.polys.rings import ring


@pytest.mark.parametrize("constructor", [ring, puiseux_ring])
def test_zero_series_even_and_odd_values(constructor):
    r, x = constructor("x", QQ)
    zero, one = r(0), r(1)
    assert rs_cos(zero, x, 5) == one
    assert rs_sin(zero, x, 5) == zero
    assert rs_cosh(zero, x, 5) == one
    assert rs_sinh(zero, x, 5) == zero
    assert rs_cos_sin(zero, x, 5) == (one, zero)
    assert rs_cosh_sinh(zero, x, 5) == (one, zero)


@pytest.mark.parametrize("constructor", [ring, puiseux_ring])
def test_pure_constant_series_keeps_function_value(constructor):
    r, x = constructor("x", EX)
    a = symbols("a")
    p = r(a)
    for series, function in [
        (rs_cos, cos),
        (rs_sin, sin),
        (rs_cosh, cosh),
        (rs_sinh, sinh),
    ]:
        result = series(p, x, 5)
        assert result == r(EX(function(a)))
        assert type(result) is type(p)
        assert result.ring == r
    assert rs_cos_sin(p, x, 5) == (r(EX(cos(a))), r(EX(sin(a))))
    assert rs_cosh_sinh(p, x, 5) == (r(EX(cosh(a))), r(EX(sinh(a))))
