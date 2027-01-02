"""Every digit shown of a special function is right, however much the function
magnifies the rounding of its argument: for large arguments, and beside zeros
and singular points. A sign or a comparison is never read off rounding error.

References: mpmath 1.3 with 120 digits, checked with 200.
"""

import mpmath
import pytest
from hypothesis import assume, example, given
from hypothesis import strategies as st
from sympy_bela.sympy import *
from sympy_bela.sympy import Eq, Float, Max, Rational, hyper, log, meijerg, oo, pi, sign

REFERENCES = [
    (
        "besselj(0, Rational(10**30, 7))",
        "1.772811617175290423924756011171081745034e-15",
    ),
    (
        "besselj(2, Rational(10**15, 7))",
        "-0.00000001713666911721992532498860443480949338009",
    ),
    ("bessely(0, Rational(10**30, 7))", "1.14607040646785785188218327101342128965e-15"),
    (
        "besseli(1, Rational(10**4, 7))",
        "2.779927545274229468669830831822968019454e+618",
    ),
    (
        "besselk(0, Rational(10**15, 7))",
        "2.142616828088425125410006114018270335842e-62042068843329",
    ),
    ("airyai(-Rational(10**15, 7))", "-0.0001549091837288570566584561271725625498724"),
    ("airybi(-Rational(10**15, 7))", "0.00005133089302279958599724374060829339365923"),
    ("Ci(Rational(10**30, 7))", "6.844007906291871524334570716919535459995e-30"),
    ("Ei(Rational(10**4, 7))", "1.84540120229658990877229522431856968054e+617"),
    (
        "gamma(Rational(10**15, 7))",
        "2.346627687767163809515245648056655890698e+1960086782583206",
    ),
    ("erfc(Rational(10**4, 7))", "2.12487157761427028014217589965407121619e-886319"),
    ("erfi(Rational(10**4, 7))", "7.340295097044116038236246142774358588139e+886311"),
    (
        "erfc(Rational(10**30, 7))",
        "5.8105012135295289129635198629465818583108e-8863152691903098523492426916665409842742796036809521757468",
    ),
    (
        "erfi(Rational(10**30, 7))",
        "2.68430964039527227260121103381177103585680047e+8863152691903098523492426916665409842742796036809521757408",
    ),
    (
        "Ei(Rational(10**30, 7))",
        "3.18395513304529363025616173880477874359506084e+62042068843321689664446988387",
    ),
    (
        "gamma(Rational(10**30, 7))",
        "8.51193167234953487100031641060130064445481969e+4102943925440355905948093546055",
    ),
    ("fresnelc(Rational(10**8, 7))", "0.5000000209106643626818723216105282084986"),
    (
        "fresnelc(Rational(10**30, 7))",
        "0.499999999999999999999999999998555637452879336",
    ),
    (
        "fresnels(Rational(10**30, 7))",
        "0.500000000000000000000000000001696630434405106",
    ),
    (
        "besseli(1, Rational(10**30, 7))",
        "4.80095886624291553760632287520503760706414522e+62042068843321689664446988401",
    ),
    (
        "besselk(0, Rational(10**30, 7))",
        "7.29021034654061429619566111226149278052584902e-62042068843321689664446988432",
    ),
    (
        "airyai(-Rational(10**30, 7))",
        "1.09916721404992706546407735454033528062082082e-8",
    ),
    (
        "airybi(-Rational(10**30, 7))",
        "-2.68579958718322272623139048974291066399289296e-8",
    ),
    ("sinh(Rational(10**8, 7))", "3.830911977038972821377348815220152008277e+6204206"),
    ("cot(Rational(10**30, 7))", "0.2147196103270995495383064993743544306438"),
    ("zeta(Rational(1011, 50), 1000)", "1.149249149214646151034987984468148560812e-59"),
    (
        "elliptic_f(pi/2 - Rational(1, 10**30), 1)",
        "69.77069997038131582995697576198910279611",
    ),
    (
        "Ei(Rational('0.37250741078136663446'))",
        "-7.760741909304029343771664460648910321178e-21",
    ),
    (
        "Ci(Rational('0.61650548562071623378'))",
        "-2.264447938313325068591737815862983333804e-20",
    ),
    (
        "Chi(Rational('0.52382257138986440645'))",
        "-2.086205443598694549900673121726260808565e-21",
    ),
    (
        "besselj(0, Rational('2.4048255576957727686'))",
        "1.123013601399668449209578880738032450019e-20",
    ),
    (
        "airyai(Rational('-2.3381074104597670385'))",
        "-7.575003499468577306122280492207563458457e-21",
    ),
    (
        "li(Rational('1.4513692348833810503'))",
        "4.303676556218051566082748802990606819401e-20",
    ),
    (
        "digamma(Rational('1.4616321449683623413'))",
        "3.613332452371110020463790004198854664679e-20",
    ),
    (
        "hyper([1, 1], [2], 1 - Rational(1, 10**30))",
        "69.07755278982137052053974364060000378082",
    ),
    (
        "hyper([Rational(1, 2), 1], [2], 1 - Rational(1, 10**20))",
        "1.999999999800000000019999999998",
    ),
    (
        "zeta(1 + Rational(1, 10**20), Rational(1, 3))",
        "100000000000000000003.132033780020806323",
    ),
]


def value(source):
    return eval(source)


@pytest.mark.parametrize("source, reference", REFERENCES)
def test_every_digit_shown_is_right(source, reference):
    for digits in (5, 15, 30):
        assert str(value(source).evalf(digits)) == str(Float(reference, digits))


# The sign of hyper isn't decided anywhere yet.
SIGNED = [case for case in REFERENCES if not case[0].startswith("hyper")]


@pytest.mark.parametrize("source, reference", SIGNED)
def test_the_sign_is_that_of_the_value(source, reference):
    e = value(source)
    positive = not reference.startswith("-")
    assert sign(e) == (1 if positive else -1)
    assert (e > 0) == positive
    assert e.is_negative is not positive


def test_decisions_next_to_a_zero_or_a_pole():
    far = besselj(0, Rational(10**30, 7))
    assert Max(far, 0) == far
    assert Max(-far, 0) == 0
    assert abs(far) == far
    pole = hyper([1, 1], [2], 1 - Rational(1, 10**30))
    assert pole.evalf() != oo
    assert Eq(1 / pole, 0) == False


def test_piecewise_at_a_near_zero_special_value():
    # Rounding the argument to working precision used to put Ci on the
    # other side of zero, selecting the positive branch.
    near = Ci(Rational("0.61650548562071623378"))
    assert Piecewise((1, near > 0), (2, True)) == 2


@pytest.mark.parametrize("digits", range(8, 31, 2))
def test_more_digits_only_refine_the_value(digits):
    # Argument ever closer to the zero of Ci: the digits never change, and
    # the value shrinks with the distance.
    zero = "0.616505485620716233797110404100"
    near = Rational(zero[: digits + 2])
    short, long = Ci(near).evalf(15), Ci(near).evalf(40)
    assert str(short) == str(Float(long, 15))
    assert abs(long) < Rational(3, 10**digits)


@pytest.mark.parametrize("digits", [5, 15, 30])
@pytest.mark.parametrize("z", [-17 + 21 * I, 17 - 30 * I, 5 + 9 * I, 17 + 21 * I])
def test_a_small_part_beside_a_large_one(z, digits):
    # erfi is near I or -I here: its real part is about exp(re(z**2)).
    part = erfi(z).evalf(digits).as_real_imag()[0]
    asymptotic = exp(z**2) / (sqrt(pi) * z)
    asymptotic *= sum(
        factorial2(2 * n - 1) / (2 * z**2) ** n if n else 1 for n in range(12)
    )
    true = asymptotic.evalf(60).as_real_imag()[0]
    # Right, or no digit is claimed.
    assert part._prec == 1 or abs(part / true - 1) < Rational(1, 10**4)


@pytest.mark.parametrize("order", range(6))
@pytest.mark.parametrize("digits", [2, 5, 15])
def test_few_digits_of_a_large_argument(order, digits):
    z = Rational(180050314132325924658780535920, 11)
    for f in (jn, yn, besselj, bessely):
        short, long = f(order, z).evalf(digits), f(order, z).evalf(40)
        assert abs(short / long - 1) < Rational(1, 10 ** (digits - 1))


@pytest.mark.parametrize(
    "x, k, true",
    [
        ("-49.286271194258234", "-484.70500848322325", "-2.3894628768591351402e-1023"),
        ("-487.2770695032696", "-229.2937636032517", "1.0328112554543312082e-589"),
    ],
)
def test_a_tiny_value_keeps_its_digits(x, k, true):
    # Small by its size, not by cancellation.
    value = ff(Float(float(x)), Float(float(k)))
    assert abs(value / Float(true, 20) - 1) < Rational(1, 10**14)


@given(
    x=st.floats(-500, 0),
    k=st.floats(-500, 0),
    digits=st.sampled_from((15, 30, 60)),
)
@example(x=-338.0836175834188, k=-424.57541303774906, digits=15)
@example(x=-174.53276348007313, k=-463.78185666622863, digits=60)
def test_a_rising_factorial_far_below_one_is_rounded_right(x, k, digits):
    # As small as 1e-2500 by its size: every bit claimed is right, against
    # mpmath at the exact binary arguments.
    assume(x != int(x) and x + k != int(x + k))
    value = rf(Float(x, digits), Float(k, digits)).evalf(digits)
    with mpmath.workprec(3 * value._prec + 64):
        true = mpmath.rf(mpmath.mpf(x), mpmath.mpf(k))
        got = mpmath.mpf(value._mpf_)
        assert abs(got / true - 1) <= mpmath.mpf(2) ** (1 - value._prec)


def test_an_unresolved_value_claims_nothing():
    # A zero that no precision proves: not even its sign is known.
    hidden = sqrt(2) + sqrt(3) - sqrt(5 + 2 * sqrt(6))
    assert (1 / hidden).evalf() == 1 / hidden
    # Beside 1 the difference of algebraic numbers is proved to be zero.
    assert log(1 + hidden).evalf() == 0
    assert sign(hidden).evalf() == sign(hidden)


@pytest.mark.parametrize("power", [5, 16, 25, 90, 200, 5000])
@pytest.mark.parametrize("sign", [1, -1])
def test_log_beside_one(power, sign):
    t = Rational(sign, 10**power)
    for digits in (2, 15, 30):
        value = log(1 + t).evalf(digits)
        assert abs(value / (t - t**2 / 2) - 1) < Rational(1, 10 ** min(digits - 1, 9))
        assert value._prec > 1
    assert Max(log(1 + t), 0) == (log(1 + t) if sign > 0 else 0)


def test_log_of_a_float_one():
    assert log(Float("1.0")).evalf() == 0
    assert log(Float("1.0"), evaluate=False).evalf() == 0
    assert str(log(Float("-1.0"), evaluate=False).evalf()) == "3.14159265358979*I"


def test_log_of_a_small_argument_with_chop():
    # The argument is small, but the result isn't.
    small = Rational(3, 10**89)
    assert log(small).evalf(chop=True) == log(small).evalf()
    assert str(log(small).evalf()) == str((log(3) - 89 * log(10)).evalf())


def test_log_beside_minus_one():
    # The real part is right or left open, never invented.
    for power in (20, 40, 90, 200):
        re, im = log(-1 + Rational(1, 10**power)).evalf(15).as_real_imag()
        assert str(im) == str(pi.evalf(15))
        if re._prec > 1:
            assert abs(re * 10**power + 1) < Rational(1, 2) ** (re._prec - 2)


@pytest.mark.parametrize(
    "z",
    [
        sin(2) ** 2 + cos(2) ** 2,
        cosh(2) ** 2 - sinh(2) ** 2,
        (cos(2) + I * sin(2)) ** Rational(1, 3),
        (cos(2) + sin(2)) ** 2 - 2 * sin(2) * cos(2),
        sin(1) * cos(2) + cos(1) * sin(2) - sin(3) + 1,
        cos(1) ** 4 - sin(1) ** 4 - cos(2) - 1,
        cos(1) + I * sin(1),
        (sqrt(2) + 1) * (sqrt(2) - 1),
        -((-1) ** Rational(1, 9)),
        asin(5) / Abs(asin(5)),
        I * asin(5) ** 2 / Abs(asin(5)) ** 2,
        (re(asin(5)) + I * im(asin(5))) / sqrt(re(asin(5)) ** 2 + im(asin(5)) ** 2),
    ],
    ids=str,
)
def test_log_of_a_proved_unit_modulus_is_imaginary(z):
    real = log(z).evalf().as_real_imag()[0]
    assert real == 0 and real.is_Integer
    # One part in 10**200 more isn't 0: it is right or left open.
    real = log(z * (1 + Rational(1, 10**200))).evalf().as_real_imag()[0]
    assert real.is_Float
    assert real._prec == 1 or abs(real * 10**200 - 1) < Rational(1, 10**14)


def test_a_float_argument_past_2_to_the_53():
    x = Float(2) ** 94
    assert str(gamma(x)) == str(gamma(2**94 + Rational(1, 10**40)).evalf())


@pytest.mark.parametrize("z", [Rational(1, 8), Rational(1, 3), Rational(1, 2)])
def test_positive_hyper_series_agrees_with_its_logarithmic_form(z):
    # Integrating 2*t/(1 - z*t) from 0 to 1 gives this closed form.
    reference = (-2 * (log(1 - z) + z) / z**2).evalf(55)
    result = hyper([1, 2], [3], z).evalf(35)
    assert result.is_Float and abs(result - reference) < Rational(1, 10**34)


@pytest.mark.parametrize("z", [Rational(1, 8), Rational(1, 3), Rational(1, 2)])
def test_positive_single_residue_meijer_agrees_with_its_elementary_form(z):
    b = Rational(1, 3)
    reference = (z**b * exp(-z)).evalf(55)
    result = meijerg(((), ()), ((b,), ()), z).evalf(35)
    assert result.is_Float and abs(result - reference) < Rational(1, 10**34)


@given(
    c=st.sampled_from((2, 3, 5, 7)),
    k=st.integers(3, 300),
    sign=st.sampled_from((1, -1)),
    digits=st.sampled_from((2, 15)),
)
@example(c=3, k=150, sign=-1, digits=2)
def test_li_at_an_irrational_point_beside_one(c, k, sign, digits):
    # The argument is no short number, yet it rounds to 1 until about
    # 3.3*k bits, and li's condition there is 1/|log(x)|: every digit
    # claimed is right, against mpmath (or none is).
    t = Rational(sign, 10**k)
    value = li((sqrt(c) + t) / sqrt(c)).evalf(digits)
    if value._prec == 1:
        return
    with mpmath.workprec(4 * k + 200):
        true = mpmath.li((mpmath.sqrt(c) + mpmath.mpf(sign) / 10**k) / mpmath.sqrt(c))
        assert abs(mpmath.mpf(value._mpf_) / true - 1) <= mpmath.mpf(2) ** (
            2 - value._prec
        )


@given(
    a=st.integers(-40, 40).filter(bool),
    b=st.integers(-40, 40).filter(bool),
    c=st.sampled_from((2, 3, 5)),
)
def test_log_of_a_nested_point_on_the_unit_circle(a, b, c):
    # A point of modulus 1 whose parts evalf gives with more bits than
    # asked: on the circle exactly, and the angle has every digit claimed.
    z = a + b * I * c ** Rational(1, 3) * sqrt(1 + sqrt(c))
    re_, im_ = z.as_real_imag()
    u = z / sqrt(re_**2 + im_**2)
    real = log(u).evalf().as_real_imag()[0]
    assert real == 0 and real.is_Integer
    # One part in 10**200 more is off the circle.
    real = log(u * (1 + Rational(1, 10**200))).evalf().as_real_imag()[0]
    assert real.is_Float
    assert real._prec == 1 or abs(real * 10**200 - 1) < Rational(1, 10**14)
    angle = (-I * log(u)).evalf(15)
    with mpmath.workprec(200):
        y = b * mpmath.cbrt(c) * mpmath.sqrt(1 + mpmath.sqrt(c))
        true = mpmath.atan2(y, a)
        got = mpmath.mpf(angle.as_real_imag()[0]._mpf_)
        assert abs(got / true - 1) <= mpmath.mpf(2) ** -45


@pytest.mark.parametrize("offset,re,im", [(1, 0, 1), (5, 1, 2)])
def test_principal_value_at_a_certifiably_real_transcendental_argument(offset, re, im):
    # The summands are conjugates. Neither a roundoff-sized imaginary part
    # nor chop may change the principal value on the negative real axis.
    z = -offset - exp(re + I * im) - exp(re - I * im)
    real = -offset - 2 * mpmath.exp(re) * mpmath.cos(im)
    assert real < 0
    for expr, expected in [
        (sqrt(z), mpmath.sqrt(real)),
        (log(z), mpmath.log(real)),
        (z ** Rational(1, 3), mpmath.power(real, mpmath.mpf(1) / 3)),
    ]:
        assert complex(expr.evalf(chop=True)) == pytest.approx(
            complex(expected), abs=1e-14
        )
        assert complex(expr) == pytest.approx(complex(expected), abs=1e-14)


@pytest.mark.parametrize("side", [-1, 1])
def test_complex_conversion_preserves_an_exact_axis(side):
    z = (-1 + side * I) ** Rational(2, 3)
    # Its polar angle is ±3π/4 before taking the principal power.
    value = complex(z)
    assert value.real == 0
    assert value.imag == pytest.approx(side * 2.0 ** (1 / 3), rel=1e-14)


def test_complex_conversion_accepts_a_part_that_only_rounding_leaves():
    x = Symbol("x")
    # x = 2*cos(2*pi*k/9), in radicals of conjugate complex numbers.
    roots = sorted(complex(root).real for root in solve(x**3 - 3 * x + 1, x))
    expected = sorted(2 * mpmath.cospi(mpmath.mpf(2 * k) / 9) for k in (1, 2, 4))
    assert roots == pytest.approx([float(v) for v in expected], abs=1e-14)
    # Everything cancels.
    assert abs(complex(cos(1) ** 2 + sin(1) ** 2 - 1)) < 1e-90
    assert abs(complex(Integral(cos(x), (x, 0, pi)))) < 1e-90
    value = complex(Float("0.1") * exp(I) + Float("0.1") * exp(-I))
    assert value.real == pytest.approx(0.2 * float(mpmath.cos(1)), rel=1e-14)


@pytest.mark.parametrize("scale", [1, Rational(1, 10**30)])
def test_complex_conversion_refuses_an_open_side_of_a_cut(scale):
    # Nothing proves the sum of the logarithms real: it is log(5).
    z = scale * sqrt(-5 - log(2 + I) - log(2 - I))
    try:
        value = complex(z)
    except TypeError:
        return
    true = float(scale) * float(mpmath.sqrt(5 + mpmath.log(5)))
    assert abs(value.real) < 1e-14 * true
    assert abs(value.imag) == pytest.approx(true, rel=1e-13)
