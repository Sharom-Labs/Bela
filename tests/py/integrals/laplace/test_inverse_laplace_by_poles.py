"""Inverse Laplace transforms of a rational function times a root."""

import pytest
import sympy_bela.sympy as sm

s = sm.Symbol("s")
t = sm.Symbol("t", positive=True)


@pytest.mark.parametrize(
    ("image", "original"),
    [
        (
            1 / (s * (s - 1) * sm.sqrt(s + 2)),
            sm.exp(t) * sm.erf(sm.sqrt(3 * t)) / sm.sqrt(3)
            - sm.erf(sm.sqrt(2 * t)) / sm.sqrt(2),
        ),
        (
            1 / ((s - 1) * (s - 2) * sm.sqrt(s + 2)),
            sm.exp(2 * t) * sm.erf(2 * sm.sqrt(t)) / 2
            - sm.exp(t) * sm.erf(sm.sqrt(3 * t)) / sm.sqrt(3),
        ),
    ],
)
def test_poles_beside_a_root(image, original):
    found = sm.inverse_laplace_transform(image, s, t)
    assert not found.has(sm.InverseLaplaceTransform)
    for at in (sm.Rational(1, 5), 1, 3):
        assert abs(sm.N((found - original).subs(t, at))) < 1e-12
