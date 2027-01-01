"""Convergence depends on cancellation in the complete integrand."""

import mpmath
import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("scale, frequency", [(1, 1), (3, 5), (-2, 3)])
def test_laplace_cosine_difference_has_right_half_plane(scale, frequency):
    t, z = s.symbols("t z")
    result, abscissa, condition = s.laplace_transform(
        scale * (1 - s.cos(frequency * t)) / t, t, z
    )
    assert abscissa == 0
    assert condition == s.true
    # Integration in frequency gives this value on the positive real axis.
    assert s.simplify(result.subs(z, frequency) - scale * s.log(2) / 2) == 0


def test_mellin_exponential_minus_constant_converges_on_negative_strip():
    x, z = s.symbols("x z")
    value, strip, condition = s.mellin_transform(3 * (s.exp(-x) - 1), x, z)
    assert strip == (-1, 0)
    assert condition == s.true
    # At z = -1/2, integration by parts reduces to a Gaussian integral.
    assert s.simplify(value.subs(z, -s.S.Half) + 6 * s.sqrt(s.pi)) == 0


def test_mellin_difference_of_decaying_exponentials_includes_zero():
    x, z = s.symbols("x z")
    value, strip, condition = s.mellin_transform(s.exp(-x) - s.exp(-2 * x), x, z)
    assert strip == (-1, s.oo)
    assert condition == s.true
    # The singularity at z = 0 is removable and needs no case of its own.
    assert not value.has(s.Piecewise)
    assert s.simplify(s.limit(value, z, 0) - s.log(2)) == 0
    assert value.subs(z, 1) == s.S.Half


@pytest.mark.parametrize(
    "numerator, abscissa, rest",
    [
        ("cos(2*t) - cos(3*t)", 0, "0"),
        ("1 - exp(-t)", 0, "0"),
        ("1 - exp(3*t)", 3, "0"),
        ("exp(-t) - exp(-2*t)", -1, "0"),
        ("2*exp(-t) - cos(t) - 1", 0, "0"),
        ("1 - cosh(2*t)", 2, "0"),
        ("1 - cos(t)", 0, "exp(-t)"),
    ],
)
def test_laplace_quotients_that_cancel_at_the_origin(numerator, abscissa, rest):
    t, z = s.symbols("t z")
    f = s.S(numerator) / t + s.S(rest)
    value, plane, condition = s.laplace_transform(f, t, z)
    assert plane == abscissa
    assert condition == s.true
    for point in (s.Integer(4), 4 + 3 * s.I):
        kernel = s.lambdify(t, f * s.exp(-point * t), "mpmath")
        expected = mpmath.quad(kernel, [0, 1, 4, 16, 60])
        assert abs(complex(value.subs(z, point).evalf()) - complex(expected)) < 1e-10


def test_laplace_quotient_difference_with_a_symbolic_factor():
    t, z, a = s.symbols("t z a")
    value, plane, _ = s.laplace_transform(a * (1 - s.cos(t)) / t, t, z)
    assert plane == 0
    assert s.simplify(value - a * s.log(1 + 1 / z**2) / 2) == 0
