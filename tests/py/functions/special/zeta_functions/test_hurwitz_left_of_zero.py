"""The Hurwitz zeta function far to the left of zero.

The expected values are the finite sum of the terms ``(a + k)**-s`` left of
zero and beside it, plus mpmath's zeta function at a positive argument.
"""

import mpmath
import pytest
from sympy_bela.sympy import I, N, Rational, floor, harmonic, lerchphi, sign, zeta


def shifted_sum(s, p, q, imaginary=0):
    with mpmath.workdps(50):
        a = mpmath.mpf(p) / q + mpmath.mpc(0, imaginary)
        count = -p // q + 5
        terms = mpmath.fsum((a + k) ** -s for k in range(count))
        return terms + mpmath.zeta(s, a + count)


def close(value, expected, digits):
    with mpmath.workdps(digits + 10):
        value = mpmath.mpmathify(N(value, digits)._to_mpmath(200))
        return abs(value - expected) <= abs(expected) * mpmath.mpf(10) ** (2 - digits)


@pytest.mark.parametrize("digits", [15, 40])
@pytest.mark.parametrize(
    ("s", "p", "q"), [(3, -1003, 10), (2, -101, 2), (4, -1000, 3), (2, -7, 3)]
)
def test_value_has_the_terms_beside_zero(s, p, q, digits):
    assert close(zeta(s, Rational(p, q)), shifted_sum(s, p, q), digits)


def test_complex_second_argument():
    value = zeta(2, Rational(-201, 2) + I)
    assert close(value, shifted_sum(2, -201, 2, 1), 15)


def test_functions_and_decisions_from_it():
    assert close(lerchphi(1, 2, Rational(-1003, 10)), shifted_sum(2, -1003, 10), 15)
    with mpmath.workdps(50):
        expected = mpmath.zeta(2) - shifted_sum(2, -61, 2)
    assert close(harmonic(Rational(-63, 2), 2), expected, 15)
    value = zeta(3, Rational(-1003, 10))
    assert sign(value) == -1
    assert floor(value) == -35


def test_a_sum_of_too_many_terms_is_left_alone():
    value = zeta(3, -(10**30) - Rational(1, 3))
    assert not N(value).is_Number
