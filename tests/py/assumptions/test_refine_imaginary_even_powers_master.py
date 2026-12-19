"""#30476: |z|**k for even k and imaginary z, including domain controls."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("exponent", [-8, -6, -4, -2, 0, 2, 4, 6, 8, 10])
def test_even_integer_family_has_exact_imaginary_axis_certificates(exponent):
    z = s.Symbol("z")
    expression = s.Abs(z) ** exponent
    expected = (-s.S.One) ** (s.Integer(exponent) / 2) * z**exponent
    actual = s.refine(expression, s.Q.imaginary(z))
    assert actual == expected
    # z=I*r with nonzero real r. Both signs matter; no branch assumptions
    # or floating tolerances enter these exact rational identities.
    for value in [-3, -1, 1, 2, 3]:
        replacement = s.I * s.Rational(value, 2)
        assert actual.subs(z, replacement) == expression.subs(z, replacement)


def test_symbolic_even_exponent_and_non_even_controls():
    z, k = s.symbols("z k")
    actual = s.refine(s.Abs(z) ** k, s.Q.imaginary(z) & s.Q.even(k))
    assert actual == (-s.S.One) ** (k / 2) * z**k
    for value in [1, 3, -1, s.Rational(1, 2)]:
        expression = s.Abs(z) ** value
        assert s.refine(expression, s.Q.imaginary(z)) == expression
    assert s.refine(s.Abs(z) ** 2) == s.Abs(z) ** 2
    assert s.refine(s.Abs(z) ** 2, s.Q.real(z)) == z**2
