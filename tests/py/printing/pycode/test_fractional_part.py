"""The fractional part is printed as a remainder, which needs brackets."""

import pytest
from sympy_bela.sympy import Symbol, frac, lambdify, pycode

z = Symbol("z")


# frac(1.5) is 0.5.
@pytest.mark.parametrize(
    "expr, code, value",
    [
        (frac(z), "z % 1", 0.5),
        (z * frac(z), "z*(z % 1)", 0.75),
        (frac(z) ** 2, "(z % 1)**2", 0.25),
        (-frac(z), "-(z % 1)", -0.5),
        (2 ** frac(z), "2**(z % 1)", 2**0.5),
        (frac(z) / z, "(z % 1)/z", 1 / 3),
        (frac(z) + 1, "z % 1 + 1", 1.5),
    ],
)
def test_fractional_part_in_an_expression(expr, code, value):
    assert pycode(expr) == code
    assert lambdify(z, expr, "math")(1.5) == pytest.approx(value, rel=1e-15)
