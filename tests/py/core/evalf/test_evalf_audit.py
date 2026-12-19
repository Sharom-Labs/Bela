"""An audit of evalf over the special functions: every digit shown agrees with
mpmath at a far higher precision, beside branch points, poles and zeros, for
large arguments, and in complex directions. Nightly: thousands of values.
"""

import random

import mpmath
import pytest
from mpmath import mpc, mpf
from sympy_bela import sympy as sp
from sympy_bela.sympy import I, Integer, Rational

pytestmark = pytest.mark.slow

NAMES = [
    "asin",
    "acos",
    "atanh",
    "acosh",
    "asinh",
    "atan",
    "log",
    "erf",
    "erfc",
    "erfinv",
    "gamma",
    "loggamma",
    "digamma",
    "zeta",
    "sin",
    "cos",
    "tan",
    "cot",
    "exp",
    "asech",
    "acoth",
    "acsc",
    "asec",
    "Ei",
    "li",
    "Si",
    "Ci",
    "Chi",
    "Shi",
    "erfi",
    "fresnels",
    "fresnelc",
    "airyai",
    "airybi",
    "LambertW",
]
OTHER_NAMES = {"LambertW": "lambertw"}
BASES = [Integer(0), Integer(1), Integer(-1), Rational(1, 2), Integer(-2), Integer(3)]
DISTANCES = (1, 5, 12, 20, 40, 90)


def exact(x):
    re, im = x.as_real_imag()
    return mpc(mpf(re.p) / re.q, mpf(im.p) / im.q) if im else mpf(re.p) / re.q


def wrong_parts(value, reference):
    """The parts of a value whose digits claim more than is right."""
    value, reference = sp.sympify(value), mpc(reference)
    size = abs(reference)
    for got, want in zip(value.as_real_imag(), (reference.real, reference.imag)):
        if not got.is_Float:
            # Left out: it must be far below the other part.
            if not got.is_number or abs(want) > size * mpf(10) ** -14:
                yield got, want
        elif got._prec > 1:
            error = abs(mpf(got._mpf_) - want)
            if error > abs(want) * mpf(2) ** (2 - got._prec):
                yield got, want


def audit(function, reference, arguments, digits=(15, 40)):
    bad = []
    for args in arguments:
        try:
            with mpmath.workdps(300):
                want = reference(*map(exact, args))
        except (ValueError, ZeroDivisionError, OverflowError, mpmath.mp.NoConvergence):
            continue  # a pole, or past what the reference can do
        for n in digits:
            value = function(*args).evalf(n)
            if value.has(getattr(function, "func", function)) or not value.is_finite:
                continue  # unevaluated
            with mpmath.workdps(300):
                bad += [(args, n, got, want) for got, want in wrong_parts(value, want)]
    assert not bad


def large(draw, digits):
    """A large fraction that isn't an integer."""
    q = draw.choice([3, 7, 11])
    return Rational(draw.randrange(10 ** (digits - 1), 10**digits) * q + 1, q)


def pair(name):
    return getattr(sp, name), getattr(mpmath, OTHER_NAMES.get(name, name.lower()))


@pytest.mark.parametrize("name", NAMES)
def test_beside_singular_points_and_zeros(name):
    audit(
        *pair(name),
        [
            (base + sign * Rational(1, 10**k),)
            for base in BASES
            for k in DISTANCES
            for sign in (1, -1)
        ],
    )


@pytest.mark.parametrize("name", ["log", "atan", "asin", "acosh", "atanh"])
def test_beside_singular_points_in_complex_directions(name):
    audit(
        *pair(name),
        [
            (base + Rational(1, 10**k) * direction,)
            for base in (Integer(-1), Integer(1))
            for k in DISTANCES
            for direction in (I, 1 + I, -2 + I / 3)
        ],
    )


@pytest.mark.parametrize("name", NAMES)
def test_complex_arguments(name):
    # A part far smaller than the other, or far from zero: its own rounding
    # error, not that of the whole value, is what its digits must reflect.
    draw = random.Random(name)

    def part():
        size = draw.choice([1, 1, Rational(1, 10**3), Rational(1, 10**25)])
        near = draw.choice([0, 0, 1, 2])
        return draw.choice([1, -1]) * (
            near + size * Rational(draw.randrange(1, 60), 11)
        )

    audit(*pair(name), [(part() + I * part(),) for _ in range(20)], digits=(15, 30))


LARGE = ["besselj", "bessely", "besseli", "besselk"]


@pytest.mark.parametrize(
    "name",
    [
        "sin",
        "cos",
        "airyai",
        "airybi",
        "Ci",
        "Si",
        "erfc",
        "erfi",
        "Ei",
        "gamma",
        "loggamma",
        "fresnelc",
    ],
)
def test_large_arguments(name):
    draw = random.Random(name)
    most = 8 if name in ("erfi", "erfc", "Ei", "gamma") else 30
    arguments = [
        (sign * large(draw, e),)
        for e in (2, 4, 8, 15, 30)
        if e <= most
        for sign in ((1, -1) if name.startswith("airy") else (1,))
    ]
    audit(*pair(name), arguments)


@pytest.mark.parametrize("name", LARGE)
def test_bessel_functions_of_large_arguments(name):
    draw = random.Random(name)
    audit(
        *pair(name),
        [(Integer(n), large(draw, e)) for n in (0, 5) for e in (2, 4, 15, 30)],
    )


def test_hurwitz_zeta_of_large_order_and_shift():
    draw = random.Random("zeta")
    arguments = [
        (
            Rational(draw.randrange(11 * 50, 60 * 50), 50) / scale,
            Rational(draw.randrange(1, 10**4), draw.choice([1, 3, 10])),
        )
        for scale in (1, 5)
        for _ in range(40)
    ]
    audit(sp.zeta, mpmath.zeta, arguments)
