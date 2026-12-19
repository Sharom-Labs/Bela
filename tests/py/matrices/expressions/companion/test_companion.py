"""CompanionMatrix explicit conversion: values and the immutable result class."""

import sympy_bela.sympy as s
from sympy_bela.sympy.matrices.expressions.companion import CompanionMatrix


def test_companion_conversion_has_the_fixed_immutable_result_class():
    x = s.Symbol("x")
    poly = s.Poly(x**3 + 2 * x + 3, x)
    value = CompanionMatrix(poly)
    result = value.as_explicit()
    assert type(result) is s.ImmutableDenseMatrix
    assert result == s.ImmutableDenseMatrix([[0, 0, -3], [1, 0, -2], [0, 1, 0]])
