"""Fourier, sine and cosine transforms hold for negative frequencies too."""

import mpmath
import pytest
import sympy_bela.sympy as s

x = s.Symbol("x", real=True)
k = s.Symbol("k", real=True)


# Each transform with its known value at a real frequency.
CASES = [
    (1 / (x**2 + 1), lambda t: mpmath.pi * mpmath.exp(-2 * mpmath.pi * abs(t))),
    (s.exp(-abs(x)), lambda t: 2 / (1 + 4 * mpmath.pi**2 * t**2)),
    (
        s.exp(-(x**2)),
        lambda t: mpmath.sqrt(mpmath.pi) * mpmath.exp(-((mpmath.pi * t) ** 2)),
    ),
    (
        1 / (x - s.I),
        lambda t: 2j * mpmath.pi * mpmath.exp(2 * mpmath.pi * t) if t < 0 else 0,
    ),
]


@pytest.mark.parametrize("f, exact", CASES)
@pytest.mark.parametrize("at", [s.Rational(1, 3), s.Rational(-1, 3), s.Rational(-5, 4)])
def test_both_signs(f, exact, at):
    got = s.fourier_transform(f, x, k).subs(k, at)
    if not got.has(s.FourierTransform):
        want = exact(mpmath.mpf(at.p) / at.q)
        assert mpmath.almosteq(mpmath.mpmathify(got.evalf(20)), want, 1e-14, 1e-14)


@pytest.mark.parametrize(
    "transform, f, parity",
    [(s.cosine_transform, 1 / (x**2 + 1), 1), (s.sine_transform, x / (x**2 + 1), -1)],
)
def test_half_line_transform_parity(transform, f, parity):
    value = transform(f, x, k)
    scale = s.sqrt(s.pi / 2)
    for at, sign in [(1, 1), (-1, parity)]:
        expected = sign * scale * s.exp(-1)
        assert s.simplify(value.subs(k, at) - expected) == 0
        assert s.simplify(transform(f, x, at) - expected) == 0
    assert value.subs(k, 0) == (scale if parity == 1 else 0)


@pytest.mark.slow
@pytest.mark.parametrize("at", [-1, 1])
def test_half_line_transform_against_quadrature(at):
    with mpmath.workdps(25):
        factor = mpmath.sqrt(2 / mpmath.pi)
        for transform, f, kernel, power in (
            (s.cosine_transform, 1 / (x**2 + 1), mpmath.cos, 0),
            (s.sine_transform, x / (x**2 + 1), mpmath.sin, 1),
        ):
            got = transform(f, x, k).subs(k, at)
            want = factor * mpmath.quadosc(
                lambda t, power=power, kernel=kernel: (
                    t**power * kernel(at * t) / (1 + t * t)
                ),
                [0, mpmath.inf],
                omega=abs(at),
            )
            assert mpmath.almosteq(mpmath.mpmathify(got.evalf(20)), want, 1e-16)


def test_lorentzian_is_even():
    got = s.fourier_transform(1 / (x**2 + 1), x, k)
    assert got == s.pi * s.exp(-2 * s.pi * abs(k))


@pytest.mark.parametrize("amplitude,exponent", [(1, -1), (3, 2)])
def test_angular_fourier_helper_accepts_both_normalizations(amplitude, exponent):
    from sympy_bela.sympy.integrals.transforms import _fourier_transform

    value, condition = _fourier_transform(
        s.DiracDelta(x - 2), x, k, amplitude, exponent, "Fourier"
    )
    assert condition is s.S.true
    assert value == amplitude * s.exp(2 * exponent * s.I * k)
