"""Definite integrals whose antiderivative jumps, or has a pole, between the
ends. A value must agree with quadrature that is split at the awkward points;
a divergent integral must not get a finite value.
"""

import mpmath
import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
R = s.Rational


def number(value):
    """``value`` as an ``mpc``, or None for an integral that was not done."""
    if value.has(s.Integral):
        return None
    return mpmath.mpmathify(value.evalf(20))


def quad(f, *points):
    with mpmath.workdps(20):
        return mpmath.quad(f, points)


@pytest.mark.parametrize(
    ("scale", "reverse", "expected"),
    [(1, False, s.pi * s.log(2) / 8), (2, True, -3 * s.pi * s.log(2) / 16)],
)
@pytest.mark.timeout(3)
def test_logarithmic_moment_over_matching_positive_interval(scale, reverse, expected):
    ends = (scale, 0) if reverse else (0, scale)
    result = s.integrate(s.log(scale + x) / (scale**2 + x**2), (x, *ends))
    assert result.expand(log=True, force=True) == expected


# 1/(a + b*cos(x) + c*sin(x)) over a full period, where the half-angle
# antiderivative is 0 at both ends.
@pytest.mark.parametrize(
    "a, b, c",
    [(2, s.I, 0), (3, 1 + s.I, 0), (s.I, 0, 1), (2 + s.I, 1, s.I)],
)
def test_full_period_is_not_zero(a, b, c):
    got = number(s.integrate(1 / (a + b * s.cos(x) + c * s.sin(x)), (x, 0, 2 * s.pi)))
    a, b, c = (complex(t) for t in (a, b, c))
    want = quad(
        lambda t: 1 / (a + b * mpmath.cos(t) + c * mpmath.sin(t)),
        *(mpmath.pi * k / 2 for k in range(5)),
    )
    assert got is None or mpmath.almosteq(got, want, 1e-12)


def test_full_period_closed_form():
    got = s.integrate(1 / (2 + s.I * s.cos(x)), (x, 0, 2 * s.pi))
    assert mpmath.almosteq(number(got), 2 * mpmath.pi / mpmath.sqrt(5), 1e-14)


# polynomial*(c + x**n)**p across a zero of the base.
@pytest.mark.parametrize(
    "f, lo, hi, zero",
    [
        ((x**2 - 2) ** R(1, 3), 0, 3, 2 ** mpmath.mpf(0.5)),
        ((x**2 - 1) ** R(3, 4), 0, 2, 1),
        ((x**3 - 2) ** R(1, 3), 0, 3, mpmath.cbrt(2)),
        (x * (x**2 - 4) ** R(-1, 3), 0, 3, 2),
    ],
)
def test_binomial_across_its_zero(f, lo, hi, zero):
    got = number(s.integrate(f, (x, lo, hi)))
    g = s.lambdify(x, f, "mpmath")
    want = quad(lambda t: g(mpmath.mpc(t)), lo, zero, hi)
    assert got is None or mpmath.almosteq(got, want, 1e-6)


# No finite value: a pole that isn't integrable lies inside.
@pytest.mark.parametrize(
    "f, lo, hi",
    [
        (s.exp(x) / x, -1, 1),
        (s.log(x) / (x - 2), 1, 3),
        (1 / s.log(x), R(1, 2), 2),
        (s.sinh(x) / x**2, -1, 1),
        (abs(x) / x**2, -1, 1),
        (s.exp(1 / x), -1, 1),
        (s.sqrt(x) / (x - 1), 0, 2),
        (1 / (s.sqrt(x) * (x + 4)), -5, 1),
        (1 / (x**3 - x + 1), -6, 2),
        (1 / (x**3 - 3 * x + 1), -3, 3),
    ],
)
def test_pole_inside_has_no_finite_value(f, lo, hi):
    got = s.integrate(f, (x, lo, hi))
    assert got.has(s.Integral) or got in (s.nan, s.oo, -s.oo, s.zoo)


def test_declared_positive_exponent_discharges_convergence():
    a = s.Symbol("a", positive=True)
    assert s.integrate(x**a, (x, 0, 1)) == 1 / (a + 1)


def test_positive_exponent_scope_discharges_convergence():
    a = s.Symbol("a")
    with s.assuming(a > 0):
        assert s.integrate(x**a, (x, 0, 1)) == 1 / (a + 1)
    assert s.integrate(x**a, (x, 0, 1)).has(s.Piecewise)


def test_symbolic_pole_inside():
    a = s.Symbol("a", positive=True)
    for f in (1 / (x - a), 1 / (x - a) ** 2, s.sqrt(x) / (x - a)):
        got = s.integrate(f, (x, 0, 2 * a))
        assert got.has(s.Integral) or got in (s.nan, s.oo)


@pytest.mark.parametrize("method", [False, True])
def test_extension_options_are_reserved_without_changing_integration(method):
    def integrate(limit, **kwargs):
        f = x**2
        if method:
            return f.integrate(limit, **kwargs)
        return s.integrate(f, limit, **kwargs)

    assert integrate((x, 0, 3), bela={}) == integrate((x, 0, 3)) == 9
    with pytest.raises(TypeError, match="does not support any bela options"):
        integrate((x, 0, 3), bela={"rubi": True})
    with pytest.raises(TypeError, match="mapping"):
        integrate((x, 0, 3), bela=True)


@pytest.mark.parametrize("kind", ["pole", "square", "damped"])
def test_real_improper_path_does_not_order_off_axis_splitting_points(kind):
    base = x + s.I
    if kind == "pole":
        value = s.integrate(1 / base, (x, 1, s.oo))
        assert value.as_real_imag()[0] == s.oo
        return
    f = base**-2 if kind == "square" else s.exp(-x) / base
    expected = (
        (1 - 1j) / 2
        if kind == "square"
        else quad(lambda t: mpmath.exp(-t) / (t + 1j), 1, mpmath.inf)
    )
    assert complex(s.integrate(f, (x, 1, s.oo)).evalf(20)) == pytest.approx(
        complex(expected), abs=1e-14
    )


@pytest.mark.parametrize("scale,shift,reverse", [(1, 0, False), (2, -1, True)])
@pytest.mark.slow
def test_logarithm_and_root_share_a_negative_endpoint_branch(scale, shift, reverse):
    base = scale * (x - shift)
    lo, hi = s.Integer(shift) - s.Rational(1, scale), shift
    if reverse:
        lo, hi = hi, lo
    expected = quad(lambda t: mpmath.log(t) / (mpmath.sqrt(t) + 2), -1, 0)
    expected *= (-1 if reverse else 1) / scale
    got = s.integrate(s.log(base) / (s.sqrt(base) + 2), (x, lo, hi))
    assert complex(got.evalf(20)) == pytest.approx(complex(expected), abs=1e-13)


@pytest.mark.parametrize("scale,shift", [(1, 0), (2, 1)])
def test_improper_complex_integral_preserves_slower_divergence(scale, shift):
    # The real part is asymptotic to 1/(scale*x); the imaginary part is
    # the constant -pi/2, so both integrals diverge.
    value = s.integrate(s.atanh(scale * x + shift), (x, 2, s.oo))
    assert value.as_real_imag() == (s.oo, -s.oo)


@pytest.mark.parametrize("c", [2, 3])
@pytest.mark.parametrize("value", [R(1, 2), 5])
def test_terms_of_a_mellin_transform_are_inverted_on_one_line(c, value):
    p = s.Symbol("p", positive=True)
    result = s.integrate(1 / ((x**2 + p) * (x**2 + c)), (x, 1, s.oo))
    v = mpmath.mpmathify(value)
    expected = quad(lambda t: 1 / ((t**2 + v) * (t**2 + c)), 1, mpmath.inf)
    assert abs(number(result.subs(p, value)) - expected) < 1e-12


@pytest.mark.parametrize(
    "ends", [(-s.oo, s.oo), (-s.oo, 0), (-2, 0), (-1, 1), (R(1, 2), s.oo)]
)
def test_an_integrand_that_jumps_with_atan(ends):
    result = number(s.integrate(s.exp(s.atan(1 / x)) / (1 + x**2), (x, *ends)))
    points = [mpmath.mpf(float(e)) for e in ends]
    if points[0] < 0 < points[1]:
        points.insert(1, 0)
    expected = quad(lambda t: mpmath.exp(mpmath.atan(1 / t)) / (1 + t**2), *points)
    assert result is not None and abs(result - expected) < 1e-12


@pytest.mark.parametrize("f", [s.exp(x**4), x**2 * s.exp(x**4)])
def test_an_even_integrand_with_a_growing_exponential(f):
    result = number(s.integrate(f, (x, -1, 1)))
    expected = quad(s.lambdify(x, f, "mpmath"), -1, 0, 1)
    assert result is not None and abs(result - expected) < 1e-12
