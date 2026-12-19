"""Root matching must adapt precision to separation and value magnitude."""

import pytest
from sympy_bela.sympy import AlgebraicNumber, CRootOf, Poly, Rational, symbols

x = symbols("x")


@pytest.mark.parametrize("scale", [1, 10**8, Rational(1, 10**8)])
@pytest.mark.parametrize("shift", [0, 1000])
@pytest.mark.parametrize("imaginary", [False, True])
def test_same_root_scaled_and_shifted(scale, shift, imaginary):
    sign = -1 if imaginary else 1
    f = Poly((x - shift) ** 2 - sign * 2 * scale**2, x)
    base = CRootOf(x**2 - sign * 2, 1)
    roots = f.all_roots(radicals=False)
    for coefficient, expected in [(-scale, roots[0]), (scale, roots[1])]:
        a = AlgebraicNumber(base, coeffs=[coefficient, shift])
        assert a.to_root(radicals=False) == expected
