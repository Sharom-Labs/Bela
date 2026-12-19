"""evalf quadrature must not step over a narrow peak.

Integral(exp(-10**6*(x - 1/3)**2), (x, 0, 1)).evalf() used to give
1.66e-210 at full precision (true sqrt(pi)/1000 = 1.77e-3) because every
tanh-sinh level missed the peak. The value of a Gaussian well inside the
interval is sqrt(pi/k) to far beyond the tested precision (the erf tails
are below 1e-400), so the closed form is the reference.
"""

import pytest
import sympy_bela.sympy as sympy_bela

x = sympy_bela.Symbol("x")


@pytest.mark.parametrize("k", [10**5, 10**6])
@pytest.mark.parametrize(
    "center",
    [
        sympy_bela.Rational(1, 3),
        sympy_bela.Rational(2, 7),
        sympy_bela.Rational(5, 9),
        sympy_bela.Rational(71, 100),
    ],
)
@pytest.mark.parametrize("digits", [15, 30])
def test_gaussian_peak_inside_interval(k, center, digits):
    integral = sympy_bela.Integral(sympy_bela.exp(-k * (x - center) ** 2), (x, 0, 1))
    value = integral.evalf(digits)
    reference = sympy_bela.sqrt(sympy_bela.pi / k).evalf(digits + 10)
    assert abs(value - reference) <= reference * sympy_bela.Float(10) ** (2 - digits)


def test_gaussian_peak_far_from_the_origin():
    # The points of [10**16, 10**16 + 1] agree in their first 53 bits.
    start, k = sympy_bela.Integer(10) ** 16, 10**6
    integral = sympy_bela.Integral(
        sympy_bela.exp(-k * (x - start - sympy_bela.Rational(1, 3)) ** 2), (x, start, start + 1)
    )
    reference = sympy_bela.sqrt(sympy_bela.pi / k).evalf(20)
    assert abs(integral.evalf(6) - reference) <= reference * sympy_bela.Float("1e-5")


def test_narrow_peak_decides_comparison():
    integral = sympy_bela.Integral(
        sympy_bela.exp(-(10**6) * (x - sympy_bela.Rational(1, 3)) ** 2), (x, 0, 1)
    )
    assert (integral > sympy_bela.Rational(1, 10**10)) == sympy_bela.true


@pytest.mark.parametrize(
    "integrand, a, b, reference",
    [
        (
            1 + sympy_bela.exp(-(10**7) * (x - sympy_bela.Rational(1, 3)) ** 2),
            0,
            1,
            "1.00056049912163979286993112824339",
        ),
        (
            sympy_bela.exp(-(10**6) * (x - sympy_bela.Rational(1, 3)) ** 2),
            -sympy_bela.oo,
            sympy_bela.oo,
            "0.00177245385090551602729816748334",
        ),
        (sympy_bela.exp(-((x - 1000) ** 2)), 0, sympy_bela.oo, "1.77245385090551602729816748334"),
        (
            sympy_bela.exp(-(10**10) * (x - sympy_bela.Rational(2, 7)) ** 2),
            0,
            1,
            "0.0000177245385090551602729816748334",
        ),
        (
            1 / (1 + 10**12 * (x - sympy_bela.Rational(1, 3)) ** 2),
            0,
            1,
            "0.00000314158815358979324858764338323",
        ),
    ],
    ids=["background", "whole-line", "far-along-half-line", "very-narrow", "rational"],
)
def test_visible_peak_even_when_no_quadrature_sample_is_near_it(
    integrand, a, b, reference
):
    # Independent references: the Gaussian areas follow from the Gaussian
    # integral with negligible tails, and the rational area from atan at
    # both endpoints (checked at 80 digits).
    value = sympy_bela.Integral(integrand, (x, a, b))
    assert str(value.evalf()) == str(sympy_bela.Float(reference, 15))
    if integrand.is_Add:
        assert (value > sympy_bela.Rational(10005, 10000)) == sympy_bela.true


def test_cancelling_oscillation_stays_small():
    # The grid check agrees with cancellation, so the result stays ~0.
    value = sympy_bela.Integral(sympy_bela.sin(x), (x, 0, 2 * sympy_bela.pi)).evalf(15)
    assert abs(value) < sympy_bela.Float("1e-14")
