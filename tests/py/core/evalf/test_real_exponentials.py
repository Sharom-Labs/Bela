"""A real number written with complex exponentials has no imaginary part whose
rounding could choose the side of a cut."""

import pytest
from sympy_bela.sympy import (
    I,
    N,
    Rational,
    cbrt,
    cos,
    cosh,
    exp,
    im,
    log,
    sin,
    sqrt,
    tan,
    tanh,
)


@pytest.mark.parametrize(
    "real",
    [tan(2), sin(4), cos(2), tan(2) - 3, 1 / sin(5), -cosh(3), tanh(-2)],
)
@pytest.mark.parametrize("function", [cbrt, sqrt, log, lambda e: e ** Rational(-2, 5)])
def test_the_side_of_the_cut(real, function):
    written = real.rewrite(exp)
    assert written != real
    for digits in (15, 20, 40):
        assert abs(N(function(written), digits) - N(function(real), digits)) < 10 ** (2 - digits)


def test_reported():
    assert abs(N(log(-I * (exp(4 * I) / 2 - exp(-4 * I) / 2)), 20) - N(log(sin(4)), 20)) < 1e-18
    root = N(sqrt(-I * (exp(5 * I) - exp(-5 * I))), 20)
    assert abs(root - N(sqrt(2 * sin(5)), 20)) < 1e-18
    assert im(root) > 1
