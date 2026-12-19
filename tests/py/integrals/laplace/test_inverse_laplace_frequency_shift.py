"""SymPy master #30888: F(s-a) corresponds to exp(a*t), not exp(-a*t)."""

import pytest
import sympy_bela.sympy as S


@pytest.mark.parametrize(
    "shift",
    [
        S.Integer(1),
        S.Integer(2),
        S.Rational(3, 2),
        2 + 3 * S.I,
        S.Symbol("a", positive=True),
    ],
)
def test_positive_frequency_shift_has_positive_exponent(shift):
    s, t = S.symbols("s t")
    F = S.Function("F")
    expected = S.exp(shift * t) * S.InverseLaplaceTransform(F(s), s, t, None)
    assert S.inverse_laplace_transform(F(s - shift), s, t) == expected
    assert S.inverse_laplace_transform(3 * F(s - shift), s, t) == 3 * expected


def test_frequency_shift_agrees_with_forward_correspondence():
    s, t = S.symbols("s t")
    a = S.Symbol("a", positive=True)
    f, F = S.Function("f"), S.Function("F")
    time_expression = S.exp(a * t) * f(t)
    forward = S.laplace_transform(time_expression, t, s, noconds=True)
    assert S.laplace_correspondence(forward, {f: F}) == F(s - a)
    inverse = S.inverse_laplace_transform(F(s - a), s, t)
    assert S.laplace_correspondence(inverse, {f: F}) == time_expression


def test_opposite_shift_and_time_delay_keep_their_existing_rules():
    s, t = S.symbols("s t")
    a = S.Symbol("a", positive=True)
    F = S.Function("F")
    assert S.inverse_laplace_transform(F(s + a), s, t) == S.InverseLaplaceTransform(
        F(s + a), s, t, None
    )
    assert S.inverse_laplace_transform(
        S.exp(-a * s) * F(s), s, t
    ) == S.InverseLaplaceTransform(F(s), s, t - a, None)
