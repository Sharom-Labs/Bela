"""Elliptic integrals have one value on a branch cut, whatever the precision."""

import mpmath
import pytest
from hypothesis import assume, given, settings
from hypothesis import strategies as st

from sympy_bela.sympy import (
    I, N, Rational, S, acosh, asin, asinh, elliptic_e, elliptic_f, elliptic_pi, exp, pi, sin, sqrt,
)

DIGITS = (8, 15, 25, 40)
PLACES = 23


def number(value):
    return mpmath.mpc(*(mpmath.mpf(str(part)) for part in value.as_real_imag()))


def along_path(integrand, end, parameters):
    """The integral along the straight path from 0, split where a root is near."""
    near = {0, 1}
    for parameter in parameters:
        for turn in (0, mpmath.pi):
            for sign in (1, -1):
                root = turn + sign * mpmath.asin(1 / mpmath.sqrt(parameter))
                for at in ((root / end).real, (-root / end).real):
                    if 0.001 < at < 0.999:
                        near.add(at)
    return end * mpmath.quad(lambda t: integrand(t * end), sorted(near), maxdegree=12)


def references(z, m, n):
    # An error at a root in the path counts with its square root.
    with mpmath.workdps(2 * PLACES + 10):
        end = number(N(z, 2 * PLACES + 10))
        if z.as_real_imag()[0] == 0:
            end = mpmath.mpc(0, end.imag)
        m, n = (mpmath.mpf(int(q.p)) / int(q.q) for q in (m, n))

        def root(w):
            return mpmath.sqrt(1 - m * mpmath.sin(w) ** 2)

        def pole(w):
            return 1 - n * mpmath.sin(w) ** 2

        return (
            along_path(lambda w: 1 / root(w), end, [m]),
            along_path(root, end, [m]),
            along_path(lambda w: 1 / root(w) / pole(w), end, [m, n]),
        )


@pytest.mark.parametrize(
    "z, m, n",
    [
        (asin(Rational(503, 500)), Rational(13, 9), Rational(26, 27)),
        (asin(Rational(1229, 1000)), Rational(25, 3), Rational(1, 7)),
        (-asin(Rational(1229, 1000)), Rational(25, 3), Rational(-3, 7)),
        (asin(sqrt(2)), Rational(9, 10), Rational(1, 3)),
        (pi / 2 - I * asinh(Rational(1, 2)), Rational(13, 9), Rational(1, 2)),
        (pi - I * acosh(Rational(12, 5)), Rational(-36, 25), Rational(-1, 9)),
        (-pi + I * asinh(3), S(-2), Rational(1, 3)),
        (
            asin(3 * sqrt(13) * sqrt(Rational(3, 2) + 7 * sin(Rational(61, 8)) / 4) / (13 * sqrt(1 + 5 * sin(Rational(61, 8)) / 4))),
            Rational(13, 9),
            Rational(26, 27),
        ),
    ],
)
def test_the_value_on_a_cut_is_the_integral_along_the_straight_path(z, m, n):
    values = elliptic_f(z, m), elliptic_e(z, m), elliptic_pi(n, z, m)
    with mpmath.workdps(PLACES + 15):
        for value, right in zip(values, references(z, m, n)):
            for digits in DIGITS:
                error = abs(number(value.evalf(digits)) - right)
                assert error < abs(right) * mpmath.mpf(10) ** (1.5 - min(digits, PLACES)), (value, digits)


@pytest.mark.parametrize(
    "z, m, right",
    [
        (pi + I * acosh(Rational(12, 5)), Rational(-36, 25), 3.3450133058852987 + 1.142346969211223j),
        (-pi + I * acosh(Rational(12, 5)), Rational(-36, 25), -1.6204621035516058 + 1.142346969211223j),
        (-2 * pi - I * acosh(Rational(12, 5)), Rational(-36, 25), -5.827751010603751 - 1.142346969211223j),
        (I * acosh(Rational(12, 5)), Rational(-36, 25), 0.8622756011668463 + 1.142346969211223j),
        (pi / 2 + I * acosh(Rational(12, 5)), S(3), 1.7515030955000679 - 1.17142008414677j),
        (3 * pi / 2 - I * acosh(Rational(12, 5)), S(3), 2.252806426324357 - 3.5142602524403097j),
        (pi / 2 + I * acosh(Rational(12, 5)), Rational(9, 10), 4.686742773655645 + 1.6124413487202194j),
        (asin(sqrt(1 + I)), 3 - 3 * I, 1.2340649288312975 - 0.307831883785558j),
        (asin(sqrt(1 - 2 * I)), 2 + 4 * I, -0.013643982302865154 - 0.9805015841196412j),
    ],
)
def test_the_side_of_a_cut(z, m, right):
    """`1 - m*sin(z)**2` is on the upper side of the negative axis. These are Mathematica's values."""
    for digits in DIGITS:
        assert abs(complex(elliptic_f(z, m).evalf(digits)) - right) < 1e-7


def test_an_antiderivative_on_a_cut_has_digits():
    """The amplitude is on the cut of the pole wherever `1 - 2*x**2` is negative."""
    n = 2 * sqrt(3) / (2 * sqrt(3) - 3 * I)
    m = Rational(1, 7) + 4 * sqrt(3) * I / 7

    def primitive(x):
        z = asin(x * sqrt((2 - sqrt(3) * I) / (2 * x**2 - 1)))
        return elliptic_pi(n, z, m)

    # It isn't known whether this amplitude is real.
    hidden = asin(sqrt(14) * 3**Rational(3, 4) * I * sqrt(-I * (-6 - 4 * sqrt(3) * I)) / 21)
    for value in (primitive(2), primitive(Rational(4, 5)), elliptic_pi(n, hidden, m)):
        for digits in DIGITS:
            assert all(part._prec > 1 for part in value.evalf(digits).as_real_imag())


def test_one_side_where_the_amplitude_is_hidden_at_half_a_turn():
    """The sine of the amplitude is real and above 1, which only shows in its square."""
    n, m = 4 * sqrt(3) / (6 + 4 * sqrt(3)), (4 * sqrt(3) - 6) / (4 * sqrt(3) + 6)
    whole = complex(elliptic_pi(n, pi / 2, m).evalf(20)).real
    signs = set()
    for k in range(10, 31):
        x = Rational(k, 10)
        z = asin(sqrt(2) * x * sqrt((-6 - 4 * sqrt(3)) / sqrt(3)) / (2 * sqrt(-1 - 2 * x**2)))
        for digits in (15, 30):
            real, imaginary = elliptic_pi(n, z, m).evalf(digits).as_real_imag()
            assert real._prec > 1 and imaginary._prec > 1
            assert abs(abs(real) - whole) < 1e-13
            signs.add(real * imaginary > 0)
    assert len(signs) == 1


@pytest.mark.parametrize("m", [Rational(-36, 25), S(3), Rational(9, 10)])
@pytest.mark.parametrize("height", [acosh(Rational(12, 5)), -asinh(3)])
def test_periods_and_symmetry_hold_on_the_cuts(m, height):
    for f, whole in ((elliptic_f, elliptic_f(pi / 2, m)), (elliptic_e, elliptic_e(m))):
        for start in (S(0), pi / 2):
            first = complex(f(start + I * height, m).evalf(20))
            assert abs(complex(f(-start - I * height, m).evalf(20)) + first) < 1e-13
            for turns in (-2, -1, 1, 2):
                value = complex(f(start + turns * pi + I * height, m).evalf(20))
                assert abs(value - first - 2 * turns * complex(whole.evalf(20))) < 1e-13


small = st.builds(Rational, st.integers(-40, 40), st.sampled_from([3, 7, 10]))
sizes = st.builds(Rational, st.integers(1001, 4000), st.just(1000))
amplitudes = st.one_of(
    st.builds(lambda r, sign: sign * asin(r), sizes, st.sampled_from([1, -1])),
    st.builds(lambda k, r: k * pi / 2 + I * asinh(r), st.integers(-5, 5), small),
    st.builds(lambda k, r: k * pi / 2 + I * acosh(r), st.integers(-5, 5), sizes),
    st.builds(lambda r, y: r + I * y, small, small),
)


@settings(max_examples=60, deadline=None)
@given(z=amplitudes, m=small, n=small, f=st.sampled_from([elliptic_f, elliptic_e, elliptic_pi]))
def test_all_precisions_agree(z, m, n, f):
    value = f(n, z, m) if f == elliptic_pi else f(z, m)
    assume(value.is_number and value.has(f) and value.is_finite is not False)
    best = value.evalf(40)
    assume(best.is_finite)
    for digits in (8, 15, 25):
        for part, right in zip(value.evalf(digits).as_real_imag(), best.as_real_imag()):
            if getattr(part, "_prec", 1) > 1:
                assert abs(part - right) <= abs(right) * Rational(10) ** (1 - digits), (value, digits)


@pytest.mark.parametrize("distance", [Rational(1, 10**20), Rational(-1, 10**20), Rational(1, 10**400), Rational(1, 10**900)])
def test_beside_a_cut_the_digits_are_right_or_left_out(distance):
    height, m = Rational(1, 50), Rational(13, 9)
    with mpmath.workdps(60):
        side = mpmath.mpf(10) ** -40 * (1 if distance > 0 else -1)
        parameter = mpmath.mpf(13) / 9
        end = mpmath.mpc(mpmath.pi / 2 + side, -mpmath.mpf(1) / 50)
        right = mpmath.ellipf(end, parameter)
    for digits in (8, 15, 30):
        value = elliptic_f(pi / 2 + distance - I * height, m).evalf(digits)
        for part, known in zip(value.as_real_imag(), (right.real, right.imag)):
            if part._prec > 1:
                assert abs(mpmath.mpf(str(part)) - known) < abs(known) * mpmath.mpf(10) ** (2 - min(digits, 18))


def test_the_integral_to_a_pole_has_no_digits():
    for n, z in ((2, 19 * pi / 4), (1, pi / 2), (4, -pi / 6), (Rational(1, 4), asin(2))):
        value = elliptic_pi(n, z, Rational(-23, 4)).evalf(15)
        assert not value.is_finite or all(part._prec == 1 for part in value.as_real_imag())


def test_far_from_the_real_axis():
    # Computed with mpmath 1.4 at 50 digits.
    with mpmath.workdps(60):
        right = mpmath.mpc("-0.97319712173360228135159395075074454915805850", "-0.57722637812335292388489365336156215077553728")
    for digits in DIGITS:
        value = elliptic_pi(2, Rational(11, 7) + 9 * I, Rational(13, 5)).evalf(digits)
        with mpmath.workdps(60):
            assert abs(number(value) - right) < abs(right) * mpmath.mpf(10) ** (1 - digits)
    # Along the imaginary direction the value has a limit.
    for height in (15, 40):
        value = elliptic_pi(2, 1 - height * I, 19).evalf(15)
        assert abs(complex(value) + 0.390577380833165j) < 1e-13


def test_what_is_computed_from_a_value_without_digits_has_none():
    # The side isn't known: the distance is less than any precision tried.
    vague = elliptic_f(pi / 2 + Rational(1, 10**900) - I / 50, Rational(13, 9))
    if vague.evalf(8).as_real_imag()[0]._prec > 1:
        pytest.skip("the side was found")
    for e in (vague - 3, sqrt(2) * vague - sqrt(3) * vague, (1 + I) * vague, sin(vague), exp(vague), 2**vague, sqrt(vague), (-2)**vague):
        for digits in (8, 15, 25):
            assert all(part._prec == 1 for part in e.evalf(digits).as_real_imag()), (e, digits)


@pytest.mark.parametrize("m", [Rational(-7), 2 + I])
@pytest.mark.parametrize("n", [Rational(-1, 3), 1 - I])
def test_no_jump_beside_a_multiple_of_half_a_turn(m, n):
    """Only the numerical method has an end there."""
    for f in (lambda z: elliptic_f(z, m), lambda z: elliptic_e(z, m), lambda z: elliptic_pi(n, z, m)):
        right = complex(f(pi / 2 + Rational(1, 10**9) + 3 * I / 4).evalf(15))
        for k in (12, 15, 16, 17, 18, 19, 25, 30, 200):
            for sign in (1, -1):
                for digits in (8, 15, 25):
                    value = complex(f(pi / 2 + sign * Rational(1, 10**k) + 3 * I / 4).evalf(digits))
                    assert abs(value - right) < 1e-7


def test_a_real_path_through_a_pole_has_digits():
    for args in ((Rational(10, 3), Rational(4, 3), 23 + 2 * I), (-3 + 23 * I / 7, 20, 23 * sqrt(2) / 5)):
        values = [elliptic_pi(*args).evalf(digits) for digits in (15, 30)]
        assert all(part._prec > 1 for part in values[0].as_real_imag())
        assert abs(complex(values[0]) - complex(values[1])) < 1e-13
