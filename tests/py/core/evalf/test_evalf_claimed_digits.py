"""Every digit that evalf gives is right, against mpmath at a high precision:
at complex points, and in sums where all leading digits cancel."""

import mpmath
import pytest
from hypothesis import given, settings
from hypothesis import strategies as st

from sympy_bela.sympy import (
    Abs, I, Rational, acos, acosh, acot, acoth, acsc, acsch, asec, asech, asin, asinh, atan, atanh, cos, exp, log, pi, sin, sinh,
    sqrt, tan, tanh,
)

FUNCTIONS = [
    acos, acosh, acot, acoth, acsc, acsch, asec, asech, asin, asinh, atan, atanh, cos, exp, log, sin, sinh, sqrt, tan, tanh,
]
DIGITS = (2, 5, 15, 30)
parts = st.builds(Rational, st.integers(-40, 40), st.sampled_from([1, 2, 3, 7, 16]))


def exact(q):
    return mpmath.mpf(int(q.p)) / int(q.q)


def assert_digits(value, reference):
    """Each part is right to its own precision; one of a single bit may be anything."""
    for part, right in zip(value.as_real_imag(), (mpmath.re(reference), mpmath.im(reference))):
        assert part.is_Number, value
        if part.is_Float:
            if part._prec > 1:
                found = mpmath.mpf(part._mpf_)
                assert abs(found - right) <= abs(found) * mpmath.mpf(2) ** (2.5 - part._prec), (value, right)
        else:
            assert exact(part) == right or abs(right) < mpmath.mpf(10) ** -250, (value, right)


@pytest.mark.parametrize("f", FUNCTIONS, ids=lambda f: f.__name__)
@settings(max_examples=12, deadline=None)
@given(x=parts, y=parts, places=st.sampled_from([8, 20, 40]))
def test_digits_at_a_complex_point(f, x, y, places):
    with mpmath.workprec(900):
        try:
            right = mpmath.mpc(getattr(mpmath, f.__name__)(mpmath.mpc(exact(x), exact(y)) if y else exact(x)))
        except (ValueError, ZeroDivisionError):
            return
        if not mpmath.isfinite(right) or abs(right) > 1e8:
            return
        value = f(x + I * y)
        near = [Rational(int(mpmath.nint(v * 10**places)), 10**places) for v in (right.real, right.imag)]
        rest = right - mpmath.mpc(*map(exact, near))
        for n in DIGITS:
            assert_digits(value.evalf(n), right)
            # Only digits past those of `near` are left.
            assert_digits((value - near[0] - I * near[1]).evalf(n), rest)
            assert_digits((value - near[0]).evalf(n), right - exact(near[0]))


ZEROS = [
    acot(1 + I) + atan(1 + I) - pi / 2,
    acos(1 + I) + asin(1 + I) - pi / 2,
    atan(1 + I) - I / 2 * (log(1 - I * (1 + I)) - log(1 + I * (1 + I))),
    atanh(2 + I) + I * atan(I * (2 + I)),
    sinh(1 + I) + I * sin(I * (1 + I)),
    exp(1 + I) - exp(1) * (cos(1) + I * sin(1)),
]
AROUND = [
    lambda z: z, lambda z: z * (2 + I), lambda z: z**2, Abs, sin, tan, asin, atan, lambda z: cos(z) - 1, lambda z: exp(z) - 1,
    lambda z: sin(1 + z) - sin(1), lambda z: log(1 + z), lambda z: Abs(1 + z) - 1,
]


@pytest.mark.parametrize("zero", ZEROS, ids=str)
@pytest.mark.parametrize("around", AROUND, ids=range(len(AROUND)))
def test_what_is_left_of_a_cancellation_has_no_digits(around, zero):
    value = around(zero)
    for n in DIGITS:
        assert_digits(value.evalf(n), mpmath.mpf(0))
    assert zero.is_zero is not False
    assert not zero.is_extended_positive


def test_the_angle_beside_a_part_that_cancels():
    # 1 + I*(1 + I) is I, and its real part has no digit.
    value = log(1 + I * (1 + I)).evalf()
    assert_digits(value, mpmath.mpc(0, mpmath.pi / 2))
    assert abs(value - I * (pi / 2).evalf()) < 1e-14
