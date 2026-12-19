"""The numerical integral of a translated pulse product is its overlap."""

import sympy_bela.sympy as s
from hypothesis import example, given
from hypothesis import strategies as st


@given(
    offset=st.integers(-80, 80),
    stretch=st.integers(1, 3),
    reverse=st.booleans(),
)
@example(offset=53, stretch=3, reverse=False)
def test_quadrature_of_overlapping_affine_steps(offset, stretch, reverse):
    x = s.Symbol("x")
    # Pulse x in (10, 20), sampled against a translated, reflected pulse.
    left = s.Heaviside(x - 10) - s.Heaviside(x - 20)
    right = s.Heaviside(offset - stretch * x - 5) - s.Heaviside(
        offset - stretch * x - 12
    )
    limits = (27, 11) if reverse else (11, 27)
    value = s.Integral(left * right, (x, *limits)).evalf(24, strict=True)
    end = min(20, s.Rational(offset - 5, stretch))
    start = max(11, s.Rational(offset - 12, stretch))
    expected = (-1 if reverse else 1) * max(0, end - start)
    assert abs(value - expected) < s.Rational(1, 10**23)
