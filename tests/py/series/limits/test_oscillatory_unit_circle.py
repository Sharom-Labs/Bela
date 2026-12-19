"""An oscillating argument does not make the unit-circle identity oscillate."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("side", ["+", "-", "+-"])
def test_identical_oscillating_phase_has_constant_limit(side):
    x = s.Symbol("x")
    phase = 1 / x
    assert s.limit(s.sin(phase) ** 2 + s.cos(phase) ** 2, x, 0, dir=side) == 1


@pytest.mark.parametrize("end", [s.oo, -s.oo])
def test_identity_at_infinity(end):
    x = s.Symbol("x")
    phase = x + 1 / x
    assert s.limit(s.sin(phase) ** 2 + s.cos(phase) ** 2, x, end) == 1


def test_distinct_phases_still_oscillate():
    x = s.Symbol("x")
    f = s.sin(x) ** 2 + s.cos(2 * x) ** 2
    assert s.limit(f, x, s.oo) != 1


@pytest.mark.parametrize("at", [-s.oo, s.oo])
@pytest.mark.parametrize("offset", [0, 2])
def test_limit_keeps_zero_and_oscillatory_tangent_slopes_distinct(at, offset):
    x = s.Symbol("x")
    k = s.Symbol("k", integer=True)
    expr = s.tan(k * x) + offset
    actual = s.limit(expr, x, at)
    assert actual == s.Limit(expr, x, at)
    assert actual.subs(k, 0).doit() == offset
    assert actual.subs(k, 1).doit() == s.AccumBounds(-s.oo, s.oo)
