"""The modulus of a complex germ, and loggamma left of 0."""

import random

import sympy_bela.sympy as s
import mpmath
import pytest
from hypothesis import given
from hypothesis import strategies as st

x = s.Symbol("x")
c = s.Symbol("c")


def test_abs_of_a_complex_constant():
    y = s.Symbol("y")
    assert s.limit(abs(x + c), x, 0) == abs(c)
    assert s.limit(abs(x + s.I * y), x, 0) == abs(y)
    assert s.limit((abs(1 + s.I * x) - 1) / x**2, x, 0) == s.S.Half


def test_abs_series_matches_its_value():
    rng = random.Random(496)
    for _ in range(5):
        at, way = (complex(rng.randint(-5, 5), rng.randint(1, 5)) for _ in range(2))
        base = s.Integer(int(at.real)) + s.I * int(at.imag)
        slope = s.Integer(int(way.real)) + s.I * int(way.imag)
        t = s.Symbol("t", real=True)
        f = s.series(abs(base + slope * t), t, 0, 3).removeO()
        h = s.Rational(1, 1000)
        got = complex(f.subs(t, h).evalf())
        assert abs(got - abs(at + way / 1000)) < 1e-7


@pytest.mark.parametrize("p", [-1, -3, -5, -7])
def test_loggamma_on_its_cut(p):
    at = s.Rational(p, 2)
    got = mpmath.mpmathify(s.limit(s.loggamma(x), x, at).evalf(20))
    assert mpmath.almosteq(got, mpmath.loggamma(mpmath.mpf(p) / 2), 1e-14)


def test_loggamma_series_left_of_zero():
    f = s.series(s.loggamma(x), x, 0, 4, dir="-").removeO()
    got = mpmath.mpmathify(f.subs(x, s.Rational(-1, 100)).evalf(20))
    assert abs(got - mpmath.loggamma(mpmath.mpf(-1) / 100)) < 1e-6


def test_power_with_an_exponent_near_one():
    log = s.log
    assert s.limit(x ** (1 + 1 / x) - x - log(x), x, s.oo) == 0
    assert s.limit(x * (x ** (1 / x) - 1) - log(x), x, s.oo) == 0
    f = (x + 1) ** (1 + 1 / x) - x ** (1 + 1 / (x + 1))
    assert s.limit(f, x, s.oo) == 1


@given(st.integers(1, 3), st.integers(1, 5), st.integers(1, 5))
def test_geometric_modulus_matches_the_real_ray(small, gap, height):
    # The user can evaluate the radius even when the dominant term rotates.
    a = s.sqrt(small) + height * s.I
    b = s.sqrt(small + gap + 8) - (height + 2) * s.I
    seq = 2 * a**x + 3 * b**x
    value = s.limit(abs(seq / seq.subs(x, x + 1)), x, s.oo)
    assert not value.has(s.Limit)
    with mpmath.workdps(50):
        aa = mpmath.mpc(mpmath.sqrt(small), height)
        bb = mpmath.mpc(mpmath.sqrt(small + gap + 8), -height - 2)
        t = mpmath.mpf("500.25")
        sample = abs((2 * aa**t + 3 * bb**t) / (2 * aa ** (t + 1) + 3 * bb ** (t + 1)))
        observed = mpmath.mpmathify(str(value.evalf(35)))
        assert abs(observed - sample) < mpmath.mpf("1e-29")


def test_tied_geometric_phases_do_not_have_a_modulus_limit():
    ratio = abs((2**x + (2 * s.I) ** x) / (2**x + 1))
    # On the real ray, the subsequences x=4k and x=4k+2 tend to 2 and 0.
    assert isinstance(s.limit(ratio, x, s.oo), s.Limit)


def test_radii_of_the_cubic_generating_function():
    from sympy_bela.sympy.series.formal import rational_algorithm

    n, z = s.symbols("n z")
    m = (2 * z**3 + (3 * c + 2) * z**2) / (
        3 * z**2 + (6 * c + 4) * z + 3 * c**2 + 4 * c + 1
    )
    coefficients, _, _ = rational_algorithm(m, z, n, full=True)
    shifted = coefficients.subs(n, n + 1)
    ratio = abs(s.simplify(coefficients / shifted))
    values = [
        s.limit(ratio.subs(c, root), n, s.oo)
        for root in s.roots(c**3 + 2 * c**2 + c + 1, c)
    ]
    assert all(not v.has(s.Limit) for v in values)
    # Reference radii from the smaller distances to the two poles.
    radii = sorted(complex(v.evalf(22)).real for v in values)
    assert radii == pytest.approx(
        [0.75487766624669, 0.774108492088, 0.774108492088], abs=1e-11, rel=0
    )
    assert all(abs(complex(v.evalf(22)).imag) < 1e-20 for v in values)


def test_scaled_bessel_at_infinity():
    f = s.besseli(0, x) * s.exp(-x) * s.sqrt(x)
    assert s.simplify(s.limit(f, x, s.oo) - 1 / s.sqrt(2 * s.pi)) == 0
