"""field_isomorphism_pslq for a field of degree 1."""

from sympy_bela.sympy import AlgebraicNumber, sqrt
from sympy_bela.sympy.polys.numberfields.subfield import field_isomorphism_pslq


def test_rational_in_the_rationals():
    # 3 as a polynomial of degree 0 in the other number.
    assert field_isomorphism_pslq(AlgebraicNumber(3), AlgebraicNumber(7)) == [3]


def test_coefficients_too_large_to_find():
    # The search finds coefficients up to 10**10 only.
    assert field_isomorphism_pslq(AlgebraicNumber(10**30), AlgebraicNumber(7)) is None


def test_quadratic_field():
    # sqrt(2) = sqrt(8)/2
    a, b = AlgebraicNumber(sqrt(2)), AlgebraicNumber(sqrt(8))
    assert field_isomorphism_pslq(a, b) == [sqrt(2) / sqrt(8), 0]
