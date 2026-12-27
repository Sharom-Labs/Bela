"""Definite integrals whose integrand crosses a branch cut of its own: the
value of the antiderivative at the ends alone says nothing there."""

import cmath
import math

import pytest
from sympy_bela.sympy import I, Integral, acoth, exp, integrate, log, pi, sqrt, symbols

x = symbols("x")
CASES = [
    (sqrt(exp(I * x)), 2 * pi, 4),
    (sqrt(1 + exp(I * x)), 2 * pi, 2 * math.pi),
    (exp(I * x) ** (1 / 3), 2 * pi, 3 * math.sqrt(3)),
    (sqrt(2 + 3 * exp(I * x)), 2 * pi, 9.40408687),
    (log(2 * exp(I * x)), 2 * pi, 2 * math.pi * math.log(2)),
    (log(1 + 2 * exp(I * x)), 2 * pi, 2 * math.pi * math.log(2)),
    (x * sqrt(exp(I * x)), 2 * pi, 12.56637061 - 4.56637061j),
    (log(exp(I * x)), 3 * pi, 0.5j * math.pi**2),
]


@pytest.mark.parametrize("integrand, end, expected", CASES, ids=str)
def test_right_or_unevaluated(integrand, end, expected):
    value = integrate(integrand, (x, 0, end))
    if not value.has(Integral):
        assert cmath.isclose(complex(value.evalf()), expected, abs_tol=1e-6)


@pytest.mark.parametrize(
    "exponent, start, end, expected",
    [
        (I * x, 0, 3 * pi, I * pi**2 / 2),
        (-2 * I * x, 0, 3 * pi / 2, -I * pi**2 / 4),
        (x + I * (x + pi / 2), 3 * pi, 0, -9 * pi**2 / 2),
    ],
)
def test_logarithm_of_a_phase(exponent, start, end, expected):
    assert integrate(log(exp(exponent)), (x, start, end)) == expected


@pytest.mark.parametrize("a,b,expected", [(0, 1, log(2) - I * pi / 2), (-1, 1, 0)])
def test_acoth_uses_one_sided_values_at_its_zero_argument(a, b, expected):
    # On 0 < x < 1, acoth(x) = atanh(x) - i*pi/2. Its value at
    # zero is on the opposite side and does not belong to that integral.
    assert integrate(acoth(x), (x, a, b)) == expected


@pytest.mark.parametrize(
    "trig,scale,frequency,a,b",
    [("sin", 2, 1, -1, 1), ("sinh", -3, 2, 2, -1)],
)
@pytest.mark.slow
def test_log_times_trig_at_zero_uses_the_principal_branch(trig, scale, frequency, a, b):
    import mpmath
    import sympy_bela.sympy as s

    f = getattr(s, trig)(frequency * x) * log(scale * x)
    with mpmath.workdps(25):
        wave = getattr(mpmath, trig)
        expected = mpmath.quad(
            lambda t: wave(frequency * t) * mpmath.log(scale * t), [a, 0, b]
        )
    assert complex(integrate(f, (x, a, b)).evalf(20)) == pytest.approx(
        complex(expected), rel=1e-12
    )


@pytest.mark.parametrize("power, wave, a, b", [(2, "sin", -1, 1), (1, "cos", 2, -1)])
@pytest.mark.slow
def test_fractional_power_is_integrated_on_both_sides_of_zero(power, wave, a, b):
    import mpmath
    import sympy_bela.sympy as s

    base = x**2 if power == 2 else -x
    integrand = base ** s.Rational(1, 3) * getattr(s, wave)(x)
    with mpmath.workdps(25):
        third = mpmath.mpf(1) / 3
        trig = getattr(mpmath, wave)
        expected = mpmath.quad(
            lambda t: (t**2 if power == 2 else -t) ** third * trig(t), [a, 0, b]
        )
    assert complex(integrate(integrand, (x, a, b)).evalf(20)) == pytest.approx(
        complex(expected), abs=1e-12
    )
