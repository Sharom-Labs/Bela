import pytest
import sympy_bela.sympy as s


def test_solve_declines_nonisolated_zero_base_power_roots():
    x = s.Symbol("x")
    expr = (x - s.I) * s.Pow(0, x)
    assert expr.subs(x, 1) == 0
    assert expr.subs(x, s.I) is s.nan
    with pytest.raises(NotImplementedError, match="non-isolated roots"):
        s.solve(expr, x)
    region = s.solveset(expr, x)
    assert region.contains(1) is s.true
    assert region.contains(s.I) is not s.true


def test_solve_zero_base_guard_keeps_isolated_roots():
    x = s.Symbol("x")
    assert s.solve((x - s.I) * 2**x, x) == [s.I]


@pytest.mark.parametrize("degree", [3, 4])
def test_solve_does_not_drop_a_vanishing_beta_exponent(degree):
    x, y = s.symbols("x y")
    w = s.Symbol("w", nonzero=True)
    a = -s.S.Half
    expr = (x**degree + 2 * y) ** (s.beta(x, w) ** s.Rational(1, 3))
    assert expr.xreplace({x: a, w: a, y: -(a**degree) / 2}) == 1
    with pytest.raises(NotImplementedError, match="beta exponent"):
        s.solve(expr, x)
    region = s.solveset(expr, x).xreplace({w: a, y: -(a**degree) / 2})
    assert region.contains(a) is not s.true
