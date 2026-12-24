"""Every digit that evalf gives is right, against mpmath at a high precision:
at complex points, and in sums where all leading digits cancel."""

import mpmath
import pytest
from hypothesis import given, settings
from hypothesis import strategies as st

from sympy_bela.sympy import (
    Abs, I, Rational, acos, acosh, acot, acoth, acsc, acsch, arg, asec, asech, asin, asinh, atan, atanh, conjugate, cos, elliptic_e, elliptic_f, elliptic_pi, exp, im, log, pi, sin, sinh,
    re, sqrt, tan, tanh,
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


def test_parts_of_a_product_that_cancel_or_are_small():
    z = sqrt(Rational(13, 6) - Rational(13, 6) * I)
    # The imaginary part is ad + bc = 0, and so is the one of the root.
    product = tan(z) * tan(conjugate(z, evaluate=False))
    w = (15 + Rational(23, 12) * I) * (27 + Rational(24, 5) * I)
    small = w / sqrt(1 - w**2)
    with mpmath.workprec(900):
        point = mpmath.sqrt(mpmath.mpc(exact(Rational(13, 6)), -exact(Rational(13, 6))))
        right = abs(mpmath.tan(point)) ** 2
        near = Rational(int(mpmath.nint(mpmath.sqrt(right) * 10**12)), 10**12)
        at = mpmath.mpc(15, exact(Rational(23, 12))) * mpmath.mpc(27, exact(Rational(24, 5)))
        for n in DIGITS:
            assert_digits(product.evalf(n), right)
            assert_digits((sqrt(product) - near).evalf(n), mpmath.sqrt(right) - exact(near))
            assert_digits(small.evalf(n), at / mpmath.sqrt(1 - at**2))
            assert_digits((small**3 * w).evalf(n), (at / mpmath.sqrt(1 - at**2)) ** 3 * at)


def test_a_part_that_is_zero_on_a_branch_cut():
    # Its imaginary part is zero, but not visibly.
    third, sixth = (-3) ** Rational(1, 3), (-3) ** Rational(5, 6)
    for shift in (0, 1):
        number = shift + sixth / 2 - third / 2
        with mpmath.workprec(900):
            root = mpmath.mpf(3) ** (mpmath.mpf(1) / 3)
            value = -root / 4 - mpmath.sqrt(3) * mpmath.mpf(3) ** (mpmath.mpf(5) / 6) / 4 + shift
            for n in DIGITS:
                assert_digits(log(number).evalf(n), mpmath.mpc(mpmath.log(-value), mpmath.pi))
                assert_digits(sqrt(number).evalf(n), mpmath.mpc(0, mpmath.sqrt(-value)))


def test_an_argument_of_an_argument_has_a_value():
    # Each level writes the last one several times; these ran for minutes or hours.
    for z in (1 - Rational(8, 3) * I, -Rational(3, 2) - Rational(23, 2) * I):
        for f in (asin, acot):
            first = arg(f(z))
            second = arg(first)
            with mpmath.workprec(900):
                right = mpmath.arg(getattr(mpmath, f.__name__)(mpmath.mpc(exact(re(z)), exact(im(z)))))
                assert_digits(first.evalf(), right)
                for n in (3, 15):
                    assert_digits(second.evalf(n), mpmath.arg(right))


def test_the_root_of_a_product_of_conjugates():
    # The imaginary part of the product cancels to exactly zero at every precision.
    z = Rational(25, 11) + Rational(21, 10) * I
    product = sin(conjugate(z)) * sin(z)
    assert_digits(arg(sqrt(product)).evalf(), mpmath.mpf(0))
    with mpmath.workprec(900):
        right = abs(mpmath.sin(mpmath.mpc(exact(re(z)), exact(im(z)))))
        assert_digits(sqrt(product).evalf(), right)


def test_a_small_real_part_beside_an_imaginary_constant():
    with mpmath.workprec(900):
        far = mpmath.sinh(25)
        near = mpmath.tan(mpmath.mpc(exact(Rational(31, 4)), -13))
        for n in DIGITS:
            assert_digits(atanh(sinh(25)).evalf(n), mpmath.mpc(mpmath.atanh(1 / far), -mpmath.pi / 2))
            value = acot(tan(Rational(31, 4) - 13 * I))
            assert_digits(value.evalf(n), mpmath.acot(near))
            assert_digits(atanh(value).evalf(n), mpmath.atanh(mpmath.acot(near)))
            assert_digits(atan(value).evalf(n), mpmath.atan(mpmath.acot(near)))


def test_elliptic_integrals_at_the_end_of_a_strip():
    # On the cut `1 - m*sin(z)**2` counts as above the negative real axis: the
    # value is the one from the right for a positive imaginary part.
    parameter, characteristic = Rational(9, 10), Rational(1, 3)
    for turns in (Rational(1, 2), -Rational(1, 2), Rational(3, 2), Rational(5, 2)):
        for height in (acosh(Rational(5, 4)), -acosh(Rational(5, 4)), Rational(1, 100), sqrt(2)):
            z = turns * pi + I * height
            with mpmath.workprec(250):
                m, c = exact(parameter), exact(characteristic)
                side = mpmath.mpf(2) ** -200 * (1 if height > 0 else -1)
                end = mpmath.mpc(mpmath.pi * exact(turns) + side, mpmath.mpf(str(height.evalf(70))))
                references = [mpmath.ellipf(end, m), mpmath.ellipe(end, m)]
                for n in DIGITS:
                    for f, right in zip((elliptic_f, elliptic_e), references):
                        assert_digits(f(z, parameter).evalf(n), right)
            # Where that is the side of 0, it is the integral along the straight path.
            if abs(turns) < 1 and turns * height < 0:
                with mpmath.workprec(100):
                    def root(t):
                        return mpmath.sqrt(1 - m * mpmath.sin(t) ** 2)

                    def close(value, integrand):
                        integral = mpmath.quad(integrand, [0, end])
                        return abs(mpmath.mpc(*map(str, value.evalf(20).as_real_imag())) - integral) < 1e-6

                    assert close(elliptic_f(z, parameter), lambda t: 1 / root(t))
                    assert close(elliptic_e(z, parameter), root)
                    assert close(
                        elliptic_pi(characteristic, z, parameter),
                        lambda t: 1 / root(t) / (1 - c * mpmath.sin(t) ** 2),
                    )
