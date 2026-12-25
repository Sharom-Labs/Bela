"""A slowly convergent Sum must not claim digits its tail estimate lacks.

sum(1/(k*log(k)**2), (k, 2, oo)) = 2.10974280123689... (OEIS A115563).
evalf(15) printed 2.10655 and evalf(30) 2.10703 at full claimed accuracy,
and `S > 2.108` was False. Whatever digits evalf now prints must be
consistent with the true value, and the comparison must not be decided
the wrong way.
"""

import pytest
import sympy_bela.sympy as sympy_bela
from hypothesis import given
from hypothesis import strategies as st

k = sympy_bela.Symbol("k", integer=True, positive=True)
TRUE = sympy_bela.Float("2.10974280123689", 20)


@pytest.mark.parametrize("digits", [15, 30])
def test_slow_sum_digits_are_honest(digits):
    value = sympy_bela.Sum(1 / (k * sympy_bela.log(k) ** 2), (k, 2, sympy_bela.oo)).evalf(digits)
    # Read back as printed, the value must match the truth to within its
    # last shown digit (the value is near 2, so that digit's place is
    # 10**(1 - significant digits shown)).
    text = str(value)
    assert "e" not in text
    shown = len(text.replace(".", "").lstrip("0"))
    ulp = sympy_bela.Float(10) ** (1 - shown)
    assert abs(sympy_bela.Float(text, 30) - TRUE) <= 2 * ulp


@pytest.mark.slow
@given(st.integers(min_value=20, max_value=120))
def test_tiny_scale_does_not_hide_mass_in_the_tail(power):
    # Scaling this positive sum makes its missing tail much smaller than
    # the default absolute tolerance, but it still affects early digits.
    scale = sympy_bela.Rational(1, 10**power)
    s = sympy_bela.Sum(scale / (k * sympy_bela.log(k) ** 2), (k, 2, sympy_bela.oo))
    value = s.evalf(8)
    assert abs(value / scale / TRUE - 1) < sympy_bela.Rational(1, 10**7)


def test_slow_sum_comparison_not_decided_wrongly():
    s = sympy_bela.Sum(1 / (k * sympy_bela.log(k) ** 2), (k, 2, sympy_bela.oo))
    assert (s > sympy_bela.Float("2.108")) is not sympy_bela.false


def test_euler_gamma_sum_is_not_capped_as_divergent():
    # The guarded SymPy test of this sum is slow; this one always runs.
    s = sympy_bela.Sum(1 / k - sympy_bela.log(1 + 1 / k), (k, 1, sympy_bela.oo))
    assert str(s.evalf(3)) == "0.577"


# Each part decays like 1/k or slower, the summand like 1/k**2 or faster: the
# tail estimate must see the cancellation, not a divergent sum. Values from
# the closed forms (1 - gamma for the second) and 60-digit Euler-Maclaurin
# sums in mpmath.
@pytest.mark.parametrize(
    "summand, value",
    [
        (1 / k - sympy_bela.log(1 + 1 / k), "0.5772156649015328606065120900824024310422"),
        (
            sympy_bela.log(k + 1) - sympy_bela.log(k) - 1 / (k + 1),
            "0.4227843350984671393934879099175975689578",
        ),
        (
            sympy_bela.pi / 2 - sympy_bela.atan(k) - 1 / (k + 1),
            "0.7244246555660003372810195677144941096177",
        ),
        (
            k - sympy_bela.sqrt(k**2 + 1) + 1 / (2 * k),
            "0.1090152815952125765968699205073719671288",
        ),
    ],
    ids=["euler-gamma", "one-minus-gamma", "arctangent", "square-root"],
)
@pytest.mark.slow
@pytest.mark.parametrize("digits", [15, 40])
def test_cancelling_summand_keeps_its_digits(summand, value, digits):
    s = sympy_bela.Sum(summand, (k, 1, sympy_bela.oo)).evalf(digits)
    # All the digits asked for, and all of them right.
    assert str(s) == str(sympy_bela.Float(value, 45).evalf(digits))


@pytest.mark.slow
def test_slow_sum_hidden_by_cancellation_is_not_trusted():
    # 1/log(k) - 1/log(k + 1) is about 1/(k*log(k)**2) and telescopes to
    # 1/log(2) = 1.4426950...; evalf(15) claimed 1.4395 for it.
    s = sympy_bela.Sum(1 / sympy_bela.log(k) - 1 / sympy_bela.log(k + 1), (k, 2, sympy_bela.oo))
    value = s.evalf(15)
    shown = len(str(value).replace(".", "").lstrip("0"))
    assert abs(sympy_bela.Float(str(value), 30) - 1 / sympy_bela.log(2)) < sympy_bela.Float(10) ** (
        1 - shown
    )


@pytest.mark.parametrize(
    "summand, expected",
    [
        (1 / (k ** sympy_bela.Rational(11, 10) + 1), "9.70407822506926430446438900968954"),
        (
            sympy_bela.log(k) / k ** sympy_bela.Rational(11, 10),
            "99.92816307577072242757214385451636",
        ),
    ],
    ids=["reciprocal-with-offset", "log-weighted"],
)
@pytest.mark.slow
def test_slow_near_p_series_keeps_the_default_digits(summand, expected):
    # The first tail from k=8 is the alternating expansion in Hurwitz zeta
    # at multiples of 11/10; the second is -zeta'(11/10). References at 100 dps.
    s = sympy_bela.Sum(summand, (k, 1, sympy_bela.oo))
    assert str(s.evalf()) == str(sympy_bela.Float(expected, 15))


# Values from mpmath's zeta(s, a) at 150 digits.
P_SERIES = [
    ("11/10", 1, "10.58444846495080982638640079173552303995"),
    ("1001/1000", 1, "1000.577288475901492732042304241022572516"),
    ("1011/50", 1000, "1.149249149214646151034987984468148560812e-59"),
]


@pytest.mark.parametrize("power, start, value", P_SERIES)
@pytest.mark.parametrize("digits", [15, 35])
def test_p_series_has_every_digit_asked_for(power, start, value, digits):
    # The tail of a power has a closed form, so neither a slow decay nor a
    # tiny sum costs digits: evalf(15) of the first claimed 10.6, and the
    # last is far below any fixed tolerance.
    s = sympy_bela.Sum(k ** -sympy_bela.Rational(power), (k, start, sympy_bela.oo)).evalf(digits)
    assert str(s) == str(sympy_bela.Float(value, 40).evalf(digits))


def test_sum_of_two_poisson_variables_has_the_correct_mass_at_zero():
    from sympy_bela.sympy.stats import Poisson, density

    x, y = Poisson("x", 3), Poisson("y", 6)
    # The variables are nonnegative. Their sum is zero only when both
    # are zero, which has probability exp(-3) * exp(-6).
    actual = density(x + y)(0).evalf(24, strict=True)
    expected = sympy_bela.exp(-9).evalf(38)
    assert abs(actual - expected) < sympy_bela.Rational(1, 10**26)


@pytest.mark.parametrize("point", [sympy_bela.S(-1), sympy_bela.S.Half, sympy_bela.S(2)])
def test_density_of_three_independent_poisson_counts(point):
    from sympy_bela.sympy.stats import Poisson, density

    a, b, c = (Poisson(name, rate) for name, rate in zip("abc", [1, 2, 3]))
    expected = 18 * sympy_bela.exp(-6) if point == 2 else sympy_bela.S.Zero
    assert density(a + b + c)(point) == expected
