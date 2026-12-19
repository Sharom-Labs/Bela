"""Exact integer conversion: truncation returns a Python int without losing
precision, int() of huge irrational expressions is certified by an interval
(SymPy #28307), and int() of nonreal expressions raises (#28231)."""

import math
from fractions import Fraction

import pytest
import sympy_bela.sympy as s
from mpmath.ctx_iv import MPIntervalContext


@pytest.mark.parametrize(
    "expression,expected",
    [
        (s.pi, 3),
        (-s.E, -2),
        (s.sqrt(2), 1),
        (s.sqrt(2) - 2, 0),
        (s.log(7), 1),
        (s.exp(5), 148),
        (s.sin(5), 0),
        (s.Integer(0), 0),
        (s.Integer(-17), -17),
        (s.Rational(7, 3), 2),
        (s.Rational(-7, 3), -2),
        (s.Float("1.9999999999999999999999999999", 50), 1),
        (s.Float("-1.9999999999999999999999999999", 50), -1),
        (s.Rational(2**4096 + 1, 3), (2**4096 + 1) // 3),
        (-s.Rational(2**4096 + 1, 3), -((2**4096 + 1) // 3)),
    ],
)
def test_truncation_returns_exact_builtin_integer(expression, expected):
    for result in [expression.__trunc__(), math.trunc(expression)]:
        assert type(result) is int
        assert result == expected


@pytest.mark.parametrize(
    "expression",
    [s.Symbol("x"), s.Symbol("n", integer=True), s.oo, -s.oo, s.zoo, s.nan, s.I],
)
def test_truncation_preserves_invalid_operand_errors(expression):
    with pytest.raises(TypeError):
        math.trunc(expression)


A857 = int(
    "200829212952178927690909380949249948846461002549293765663931"
    "695493228490311245625332991209824760595495085562557651697891"
    "081559764342218116754386067315347927714197626480253219546461"
    "109143700506913638072400645037349873738547576011048498684505"
    "520181585966267100"
)


def _fibonacci_log_expression(n):
    phi = (1 + s.sqrt(5)) / 2
    return 2**n * s.log(phi) / s.log(10) - s.Rational(1, 2) * s.log(5) / s.log(10)


def test_int_of_huge_irrational_expression():
    # The complete original test_round is additionally replayed at integration.
    assert int(_fibonacci_log_expression(857)) + 1 == A857


@pytest.mark.parametrize("n", [16, 63, 256, 857])
def test_int_against_independent_directed_interval(n):
    iv = MPIntervalContext()
    iv.dps = 350
    phi = (1 + iv.sqrt(5)) / 2
    value = 2**n * iv.log(phi) / iv.log(10) - iv.log(5) / (2 * iv.log(10))

    def exact(endpoint):
        sign, mantissa, exponent, _ = endpoint
        numerator = -int(mantissa) if sign else int(mantissa)
        return (
            Fraction(numerator << int(exponent))
            if exponent >= 0
            else Fraction(numerator, 1 << -int(exponent))
        )

    lower, upper = map(exact, value._mpi_)
    # Directed interval endpoints have the SAME integer part: a certificate,
    # not a rounded decimal/reference engine guess.
    expected = lower.numerator // lower.denominator
    assert expected == upper.numerator // upper.denominator
    assert int(_fibonacci_log_expression(n)) == expected
    assert int(-_fibonacci_log_expression(n)) == -expected
    if n == 857:
        assert expected + 1 == A857


@pytest.mark.parametrize("value", [s.I / 3, s.I / 200])
def test_int_of_nonreal_raises(value):
    # #28231: even when two-decimal rounding drops the imaginary component,
    # a nonreal expression cannot be converted to an integer.
    with pytest.raises(
        TypeError, match="Cannot convert non-comparable expression to int"
    ):
        int(value)
