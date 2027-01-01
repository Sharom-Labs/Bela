"""evalf accuracy against independent numerical certificates: the original
#28790/#30591 inputs and ill-conditioned special-function arguments."""

from fractions import Fraction

import mpmath as mp
import pytest
import sympy_bela.sympy as s
from hypothesis import assume, example, given
from hypothesis import strategies as st


@pytest.mark.parametrize("power", [10, 9])
def test_original_log_increment_comparison(power):
    # #28790: the exact increment is positive, not numerically zero.
    x = 20 + s.log(1 + s.S(10) ** -power)
    assert x > 20


def test_original_nonintegral_hypergeometric_ratio():
    # #30591, exact original inputs and BOTH original absolute-error checks.
    x = s.Symbol("x", integer=True, positive=True)
    total = s.Sum(1.9**x / s.factorial(x), (x, 0, s.oo))
    assert str(total.evalf()) == "6.68589444227927"
    assert abs((total - s.exp(s.Rational(19, 10))).evalf()) < 1e-12
    t = s.Symbol("t", integer=True, nonnegative=True)
    weighted = s.Sum(1.9**t * t / s.factorial(t), (t, 0, s.oo))
    assert str(weighted.evalf()) == "12.7031994403306"
    assert abs((weighted - 19 * s.exp(s.Rational(19, 10)) / 10).evalf()) < 1e-12


@pytest.mark.parametrize("base", [0.7, 1.2, 1.9, 2.3])
@pytest.mark.parametrize("digits", [5, 15, 30])
def test_exponential_generating_function_invariant(base, digits):
    n = s.Symbol("n", integer=True, positive=True)
    value = s.Sum(s.Float(base) ** n / s.factorial(n), (n, 0, s.oo)).evalf(digits)
    with mp.workdps(100):
        # mp.mpf(float) preserves the exact binary input, not decimal rounding.
        expected = s.Float(str(mp.exp(mp.mpf(base))), 90)
    assert abs(value / expected - 1) < s.Rational(1, 10) ** (digits - 2)


@given(
    numer=st.integers(-20, 20),
    phase_scale=st.integers(7, 80),
    sign=st.sampled_from((-1, 1)),
)
@example(numer=7, phase_scale=9, sign=1)
@example(numer=0, phase_scale=10, sign=-1)
def test_complex_exponential_preserves_significant_digits_in_both_components(
    numer, phase_scale, sign
):
    # Exact inputs, including an exactly absent real part and phase sizes on
    # both sides of the old fixed cutoff. Check the exact dyadic outputs;
    # a string or a conversion to Python complex can hide missing bits.
    a = s.Rational(numer, 5)
    b = s.Rational(sign, 2**phase_scale)
    parts = s.exp(a + s.I * b, evaluate=False).evalf(30).as_real_imag()
    with mp.workdps(90):
        ref = mp.exp(mp.mpc(mp.mpf(numer) / 5, mp.mpf(sign) / 2**phase_scale))
        for got, expected in zip(parts, (ref.real, ref.imag), strict=True):
            actual = s.Rational(got)
            dyadic = mp.mpf(int(actual.p)) / int(actual.q)
            assert abs(dyadic / expected - 1) < mp.mpf("1e-30")


@pytest.mark.parametrize("power", [6, 10, 30, 80])
@pytest.mark.parametrize("sign", [-1, 1])
@pytest.mark.parametrize("digits", [2, 15, 50])
def test_near_one_log_against_independent_log1p(power, sign, digits):
    increment = sign * s.Rational(1, 10) ** power
    # Cancellation at 1e-80 plus 50 output digits needs more than the default
    # 100-digit working cap; request that headroom rather than demand an
    # accuracy guarantee outside evalf's explicit resource budget.
    value = s.log(1 + increment).evalf(digits, maxn=300)
    assert value != 0
    with mp.workdps(180):
        expected = s.Float(str(mp.log1p(sign * mp.mpf(10) ** -power)), 170)
    assert abs(value / expected - 1) < s.Rational(1, 10) ** max(1, digits - 2)


def test_richardson_branch_preserves_nonintegral_denominator():
    n = s.Symbol("n", integer=True, nonnegative=True)
    # First term is rational 1/2; the ratio at n=0 is 2/7.5, not 2/7.
    # This really selects polynomial convergence, unlike the original weighted
    # exponential control. Partial fractions and digamma(2/3) give the identity.
    total = s.Sum(1 / ((s.Float(1.5) * n + 1) * (n + 2)), (n, 0, s.oo))
    result = total.evalf(30)
    assert str(result) == "0.870509375442527805897914363281"
    exact = s.Rational(1, 2) - s.pi / (4 * s.sqrt(3)) + 3 * s.log(3) / 4
    assert abs(result - exact.evalf(40)) < s.Float("1e-29")


def test_existing_integer_ratio_richardson_high_precision_control():
    n = s.Symbol("n", integer=True, positive=True)
    result = s.Sum(1 / n**2, (n, 100, s.oo)).evalf(40)
    assert str(result) == "0.01005016666333357139524566846570142253563"


def test_log_exact_one_and_branch_controls_remain():
    assert s.log(1, evaluate=False).evalf() == 0
    assert s.log(0, evaluate=False).evalf() == -s.oo
    assert str(s.log(-1, evaluate=False).evalf()) == "3.14159265358979*I"


# Ill-conditioned special-function arguments with independent Arb component
# references: midpoints of 500-bit enclosures, stored with at least twelve
# extra digits so this test needs no runtime Arb dependency.
ILL_CONDITIONED_CASES = [
    (
        "exp(-3 + I/100000000000000000000000000000000000000000)",
        30,
        "evalf",
        "0.0497870683678639429793424156500617766316996",
        "4.97870683678639429793424156500617766316996e-43",
    ),
    (
        "sqrt(-23/8 + I/100000000000000000000000)",
        30,
        "evalf",
        "2.94883912309794266915850275070694308921554e-24",
        "1.69558249578131703476613908165649227629894",
    ),
    (
        "exp((2.81574809018818 - I*0.00145155313052081)/2)",
        15,
        "evalf",
        "4.08725576075760756226282052284277363203",
        "-0.00296643496824162270789692073592931112735",
    ),
    (
        "atan(-9/4 + I/1000000000)",
        30,
        "evalf",
        "-1.15257199721566751810136784539519372218080",
        "1.64948453608247422659188267137664128702266e-10",
    ),
    (
        "gamma(-399999999999999999999999999/100000000000000000000000000)",
        30,
        "evalf",
        "4166666666666666666666666.72942156951799169",
        "0",
    ),
    (
        "loggamma(-4999999999999999999/1000000000000000000)",
        15,
        "N",
        "36.6590399311107763197822629",
        "-15.7079632679489661923132169",
    ),
    (
        "polygamma(2, -1999999999999999999999999999999/1000000000000000000000000000000)",
        30,
        "evalf",
        "-2.00000000000000000000000000000000000000000e+90",
        "0",
    ),
    (
        "erf(-2 + I/1000000000000000000)",
        30,
        "evalf",
        "-0.995322265018952734162069256367252928652226",
        "2.06669853540920538570689413065854757211066e-20",
    ),
    (
        "erf(203 + I/7)",
        30,
        "evalf",
        "1.00000000000000000000000000000000000000000",
        "4.05893571806160654335518294474703193355591e-17900",
    ),
    (
        "erfc(-15/8 + I/100000000000000000000000000000000000000000000000000)",
        30,
        "evalf",
        "1.99199005767011997029646305969122440247114",
        "-3.35458284242160745942503278619549650797744e-52",
    ),
    (
        "erfi(-25/8 + I/10000000000000000000000000000000000000)",
        30,
        "evalf",
        "-3342.78793546284722499636061102219169514497",
        "1.96612945343623136438545297060593531330609e-33",
    ),
    (
        "airyai(-19/8 + I/1000000000000000000000000000000000000)",
        30,
        "evalf",
        "-0.0258556562385696375250054242425310921458037",
        "7.00083651772207414944131007114306778327388e-37",
    ),
    (
        "airybi(-2 + I/100000000000000000000)",
        30,
        "evalf",
        "-0.412302587956398488083234054611461042034576",
        "2.78795166921169522685097569410983241403017e-21",
    ),
    (
        "hyper((2/7, 3/5), (8/7,), -7/2 + I/1000000000000000000000000000000000000)",
        30,
        "evalf",
        "0.773262132959616221851960231587898664059895",
        "3.28375333162803615820616083649006612182003e-38",
    ),
    (
        "elliptic_pi(2/7, -17/8 + I/10000000000000000000000000)",
        30,
        "evalf",
        "1.33838452113665247585053705114843332255625",
        "1.30525950568026095144246386744736567291891e-26",
    ),
    (
        "LambertW(1/100000000000000000000000000000000000 - exp(-1), -1)",
        30,
        "evalf",
        "-1.00000000000000000737330567447063766274425",
        "0",
    ),
    (
        "zeta(10000000000000000000000000000001/10000000000000000000000000000000)",
        30,
        "evalf",
        "10000000000000000000000000000000.5772156649",
        "0",
    ),
    (
        "zeta(-15/8 + I/10000000000000000000000000000000000000000000000)",
        30,
        "evalf",
        "-0.00434796602549361269090186109635246271349614",
        "-3.93527612714251844813190150559355189735764e-48",
    ),
    # Past the pole of the integrand.
    (
        "elliptic_pi(3/2, 6/5, 1/2)",
        30,
        "evalf",
        "0.75009395785731891877411885051833879978599",
        "-2.7206990463513267758911173864632335984261",
    ),
    (
        "polylog(7/3, -13/4 + I/100000000000000000000000000000000000000)",
        30,
        "evalf",
        "-2.22241572406811283142957881969280081857792",
        "5.11691540421087390321045247813852060922896e-39",
    ),
    (
        "lerchphi(-23/8 + I/1000000000000000000000000000000000000000000000000000, 7/3, 5/4)",
        30,
        "evalf",
        "0.381639141238457635541659702601922699499600",
        "3.95586696321257051495980818876288082757571e-53",
    ),
]


@pytest.mark.parametrize("source,digits,api,real,imag", ILL_CONDITIONED_CASES)
def test_ill_conditioned_evalf(source, digits, api, real, imag):
    e = s.sympify(source)
    value = s.N(e, digits) if api == "N" else e.evalf(digits)
    for got, expected in zip(value.as_real_imag(), (real, imag), strict=True):
        ref = s.Float(expected, digits + 8)
        if expected == "0":
            assert got == 0
        else:
            assert got.is_Float
            assert got._prec >= round((digits + 1) * 3.321928094887362) - 1
            assert abs((got - ref) / ref) < s.Rational(1, 10) ** (digits - 1)


def _small_float(mantissa, exponent, sign):
    # A binary Float in [1e-300, 1e-3]; references use its exact dyadic value.
    return s.Float(sign * mantissa * 10.0**-exponent)


def _exact(x):
    # The exact value of a bela number as an mpf at the current precision.
    q = s.Rational(x)
    return mp.mpf(int(q.p)) / int(q.q)


def _relative_error(got, expected):
    return abs(_exact(got) / expected - 1)


small_argument = {
    "mantissa": st.integers(1000, 9999).map(lambda m: m / 1000),
    "exponent": st.integers(3, 300),
    "sign": st.sampled_from((-1, 1)),
    "digits": st.sampled_from((15, 30)),
}


@given(order=st.sampled_from((1, 2, 3, -8, s.Rational(1, 2))), **small_argument)
@example(order=1, mantissa=1.0, exponent=20, sign=1, digits=15)
@example(order=1, mantissa=1.0, exponent=20, sign=-1, digits=30)
@example(order=1, mantissa=1.0, exponent=293, sign=1, digits=15)
@example(order=-8, mantissa=1.0, exponent=20, sign=1, digits=30)
def test_polylog_keeps_relative_precision_for_small_arguments(
    order, mantissa, exponent, sign, digits
):
    # T0384: Li_1(z) = -log(1 - z) was evaluated with 1 - z rounded first,
    # so polylog(1, 1e-20) came out as 2**-67 (SymPy 1.14 too).
    z = _small_float(mantissa, exponent, sign)
    got = s.polylog(order, z).evalf(digits)
    with mp.workdps(digits + 40):
        w = _exact(z)
        # The defining series Li_s(z) = sum z**k / k**s; |z| <= 1e-3.
        expected = mp.fsum(w**k / mp.mpf(k) ** float(order) for k in range(1, 120))
        assert _relative_error(got, expected) < mp.mpf(10) ** (2 - digits)


@given(
    order=st.sampled_from((1, 2, -1, s.Rational(1, 2))),
    a=st.sampled_from((1, s.Rational(1, 2), 2, s.Rational(7, 2))),
    **small_argument,
)
@example(order=1, a=1, mantissa=1.0, exponent=20, sign=1, digits=15)
@example(order=1, a=1, mantissa=1.0, exponent=293, sign=1, digits=15)
@example(order=1, a=2, mantissa=1.0, exponent=20, sign=-1, digits=15)
def test_lerchphi_keeps_relative_precision_for_small_arguments(
    order, a, mantissa, exponent, sign, digits
):
    # T0384: lerchphi(1e-20, 1, 1) came out as 0.99989... and
    # lerchphi(-1e-20, 1, 2) with a spurious imaginary part (SymPy 1.14 too).
    z = _small_float(mantissa, exponent, sign)
    got = s.lerchphi(z, order, a).evalf(digits)
    assert got.is_real
    with mp.workdps(digits + 40):
        w, b = _exact(z), _exact(a)
        # The defining series Phi(z, s, a) = sum z**k / (k + a)**s.
        expected = mp.fsum(w**k / (k + b) ** float(order) for k in range(60))
        assert _relative_error(got, expected) < mp.mpf(10) ** (2 - digits)


@given(
    re=st.integers(-60, 60),
    im=st.integers(-60, 60),
    a=st.fractions(Fraction(1, 9), 12, max_denominator=9),
    digits=st.sampled_from((15, 30)),
)
@example(re=33, im=0, a=Fraction(7, 3), digits=15)  # on the cut
@example(re=10, im=1, a=Fraction(7, 3), digits=30)  # near the singularity
@example(re=-60, im=0, a=Fraction(1, 2), digits=30)
def test_lerchphi_of_order_one_matches_its_integral(re, im, a, digits):
    assume((re, im) not in ((0, 0), (10, 0)))
    z = s.Rational(re, 10) + s.I * s.Rational(im, 10)
    got = s.lerchphi(z, 1, s.Rational(a.numerator, a.denominator)).evalf(digits)
    with mp.workdps(digits + 15):
        w, b = mp.mpc(re, im) / 10, mp.mpf(a.numerator) / a.denominator
        # Phi(z, 1, a) = 1/a + z*Phi(z, 1, a + 1), and the second function is
        # the integral of t**a/(1 - z*t) from 0 to 1. On the cut the value is
        # the one from below, where the singularity 1/z is above the path.
        path = [0, mp.mpc(0.5, 0.5 if im > 0 else -0.5), 1]
        expected = 1 / b + w * mp.quad(lambda t: t**b / (1 - w * t), path)
        value = mp.mpc(*(_exact(part) for part in got.as_real_imag()))
        assert abs(value / expected - 1) < mp.mpf(10) ** (3 - digits)


@given(
    numerator=st.integers(-99, 99).filter(bool),
    exponent=st.integers(3, 100),
    digits=st.sampled_from((15, 30)),
)
@example(numerator=1, exponent=100, digits=15)
def test_polylog_order_one_matches_minus_log_one_minus_z(numerator, exponent, digits):
    # With an exact z, log(1 - z) needs no rounding of 1 - z, so the two
    # independent evaluations must agree to full relative precision.
    z = s.Rational(numerator, 10**exponent)
    got = s.polylog(1, z).evalf(digits)
    expected = (-s.log(1 - z)).evalf(digits + 10, maxn=300)
    assert got != 0
    assert abs(got / expected - 1) < s.Rational(1, 10) ** (digits - 2)


def test_sqrt_on_negative_axis_after_exact_complex_cancellation():
    # |2+i*sqrt(23)| squared is 27, so |u| squared is 3 and 3/u=conj(u).
    u = (2 + s.I*s.sqrt(23))**s.Rational(1, 3)
    value = s.sqrt(-10 + u + 3/u).evalf(35, strict=True)
    real, imag = value.as_real_imag()
    assert real == 0
    # This is exactly on the principal cut: the imaginary part is positive,
    # not near zero and not the limit approached from the lower half-plane.
    with mp.workdps(55):
        re_u = mp.re(mp.root(mp.mpc(2, mp.sqrt(23)), 3))
        assert abs(mp.mpf(str(imag)) - mp.sqrt(10 - 2*re_u)) < mp.mpf('1e-33')
