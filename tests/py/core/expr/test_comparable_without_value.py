"""Comparisons of numbers that have no numeric value."""

from sympy_bela.sympy import I, Rational, besselj, gamma, jn, sqrt


def test_root_of_a_sum_without_a_value():
    # The comparison evaluated ever larger real and imaginary parts.
    value = abs(
        (-0.3 + 1.5 * I) ** 0.1666666 * jn(Rational(-1, 6), 3 * I / 2 - Rational(1, 3))
        + 1.5
    )
    assert value.is_comparable is False
    comparison = value < 1e-12
    assert comparison.is_Relational


def test_root_of_a_sum_with_a_complex_function_value():
    # The parts of the root aren't expanded, only its value counts.
    bessel = besselj(Rational(1, 3), 3 * I / 2 - Rational(1, 3))
    size = abs((-0.3 + 1.5 * I) ** 0.1666666 * bessel + 1.5)
    assert size.is_comparable is False
    assert sqrt(gamma(Rational(1, 3)) + 2).is_comparable is True
    assert sqrt(gamma(Rational(1, 3)) + 2) < 3
    assert sqrt(gamma(Rational(1, 3)) - 5).is_comparable is False
