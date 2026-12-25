"""apart and radsimp keep the value of an expression at special points
(signed infinities, conjugate zeros)."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("full", [False, True])
@pytest.mark.parametrize("sign", [-1, 1])
def test_apart_keeps_signed_infinity_at_negative_real_points(full, sign):
    x = s.Symbol("x", real=True)
    original = (x + 2) * (x + sign * s.oo)
    assert s.apart(original, x, full=full).subs(x, -1) == sign * s.oo
    assert s.apart((x + 2) * (x + 3), x, full=full) == x**2 + 5 * x + 6


@pytest.mark.parametrize(
    "a,b",
    [
        (1, -7),
        (1, -2),
        (1, 1),
        (1, 3),
        (2, -3),
        (2, -1),
        (2, 1),
        (2, 3),
        (2, 7),
        (3, -9),
        (3, -5),
        (3, -2),
        (3, 5),
        (3, 7),
        (4, 8),
        (5, -9),
        (5, -6),
        (5, -2),
        (5, 1),
        (6, 2),
        (6, 3),
        (6, 4),
        (6, 9),
        (7, -5),
        (7, -1),
        (7, 9),
        (8, -9),
        (8, -6),
        (8, -4),
        (8, -1),
        (8, 4),
        (9, 1),
        (9, 4),
    ],
)
def test_radsimp_preserves_value_at_conjugate_zero(a, b):
    x, y = s.Symbol("x", real=True), s.Symbol("y", positive=True)
    original = 1 / (a * x + b * s.sqrt(y))
    result = s.radsimp(original)
    assert result.subs({x: s.Rational(2 * b, a), y: 4}) == s.Rational(1, 4 * b)
    assert result.subs({x: s.Rational(3 * b, a), y: 4}) == s.Rational(1, 5 * b)
    assert result.subs({x: s.Rational(-2 * b, a), y: 4}) == s.zoo
    assert s.radsimp(original, symbolic=False) == original


@pytest.mark.parametrize("wrap", [lambda r: r**2, s.sin, s.Function("f")])
def test_radsimp_preserves_a_nested_value_at_conjugate_zero(wrap):
    x = s.Symbol("x")
    original = wrap(1 / (1 + s.sqrt(s.re(x))))
    assert s.radsimp(original).subs(x, 1 + s.I) == wrap(s.Rational(1, 2))
