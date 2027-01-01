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
