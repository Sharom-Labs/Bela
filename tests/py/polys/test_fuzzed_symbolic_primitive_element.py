"""A single primitive element can have a symbolic coefficient domain."""

import sympy as reference
from sympy_bela.sympy import Symbol, sqrt, srepr, to_number_field


def test_single_symbolic_radical_preserves_the_minimal_polynomial():
    z = Symbol("z")
    u = Symbol("u")
    number = to_number_field(sqrt(2 * z), gen=u)
    expected = reference.to_number_field(
        reference.sqrt(2 * reference.Symbol("z")), gen=reference.Symbol("u")
    )
    assert srepr(number) == reference.srepr(expected)
    assert number.minpoly.as_expr() == u**2 - 2 * z
    assert str(number.minpoly.domain) == str(expected.minpoly.domain)
    assert number.coeffs() == [1, 0]
    assert number.as_expr() == sqrt(2 * z)


def test_linear_symbolic_extension_reduces_the_identity_representative():
    z = Symbol("z")
    number = to_number_field(z)
    assert number.minpoly.degree() == 1
    assert number.coeffs() == [z]
    assert number.as_expr() == z
