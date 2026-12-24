"""Powers with the variable in the exponent that cancel for some parameters."""

import pytest
from sympy_bela.sympy import I, N, Rational, integrate, symbols

a, b, x = symbols("a b x")


@pytest.mark.parametrize("f", [a**x * b**x, a**x * b ** (2 * x), x * a**x * b**x])
@pytest.mark.parametrize("base", [2, Rational(1, 3), 1 + I, -2, 1])
def test_where_the_exponent_vanishes(f, base):
    # a = 1/b or a = 1/b**2, and one ordinary value.
    F = integrate(f, x)
    for value in {1 / base, 1 / base**2, Rational(3, 2)}:
        at = {a: value, b: base}
        G = F.subs(b, base).subs(a, value)
        slope = N(G.simplify().diff(x).subs(x, Rational(2, 7)))
        expected = N(f.subs(at).subs(x, Rational(2, 7)))
        assert abs(slope - expected) < 1e-10, (value, G)
