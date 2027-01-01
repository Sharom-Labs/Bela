"""Convergence depends on cancellation in the complete integrand."""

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
    assert s.simplify(value.subs(z, 0) - s.log(2)) == 0
    assert value.subs(z, 1) == s.S.Half
