"""polylog and lowergamma at negative arguments."""

import mpmath
import pytest

from sympy_bela.sympy import E, I, Rational, lowergamma, polylog


@pytest.mark.parametrize("s, z", [("-19/2", "-4"), ("11/2", "-27/2"), ("5/2", "-1"), ("-3/2", "-100"), ("1/2", "3"), ("61/2", "-4"), ("-29", "-5"), ("-20", "-1/2"), ("-20", "-3"), ("-30", "-5/4")])
@pytest.mark.parametrize("digits", [8, 15, 40])
def test_polylog_of_a_negative_number(s, z, digits):
    s, z = Rational(s), Rational(z)
    value = polylog(s, z).evalf(digits)
    with mpmath.workdps(120):
        s, z = (mpmath.mpf(int(q.p)) / int(q.q) for q in (s, z))
        right = mpmath.polylog(s, z)
        if z < 0:
            assert value.is_real
            right = right.real
        found = mpmath.mpc(*(mpmath.mpf(str(part)) for part in value.as_real_imag()))
        assert abs(found - right) < abs(right) * mpmath.mpf(10) ** (1 - digits)


@pytest.mark.parametrize(
    "a, z",
    [(Rational(26, 5) + 9 * I, Rational(-29, 3)), (27 * E / 2, Rational(-13, 4)), (Rational(26, 5), -3), (E, -1), (Rational(7, 2), -40)],
)
def test_lowergamma_to_the_left_of_zero(a, z):
    with mpmath.workdps(60):
        first, end = (mpmath.mpc(*(mpmath.mpf(str(part)) for part in (x * Rational(1)).evalf(50).as_real_imag())) for x in (a, Rational(z)))
        # The power series of the integrand, term by term.
        right = end**first * mpmath.nsum(lambda n: (-end) ** n / mpmath.factorial(n) / (first + n), [0, mpmath.inf], method="d")
        for digits in (8, 15, 30):
            found = mpmath.mpc(*(mpmath.mpf(str(part)) for part in lowergamma(a, z).evalf(digits).as_real_imag()))
            assert abs(found - right) < abs(right) * mpmath.mpf(10) ** (1 - digits)


def test_lowergamma_at_a_pole_does_not_raise():
    for a in (0, -1, -4):
        value = lowergamma(a, Rational(-26, 7)).evalf()
        assert value.is_finite is not True
