import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("scale", [1, 10**20])
@pytest.mark.parametrize("rational", [None, False])
def test_quartic_retains_full_real_scale_zero_fiber(scale, rational):
    x, a = s.symbols("x a")
    r = s.Symbol("r", real=True)
    m = s.Symbol("m", integer=True, nonnegative=True)
    expr = a * r * x * (x**4 + scale / s.sqrt(m) - s.Float("0.1"))
    with pytest.raises(NotImplementedError, match="vanishing parameter product scale"):
        s.solve(expr, x, rational=rational)
    specialized = expr.xreplace({r: s.S.Zero, a: s.S.One, m: s.S.One})
    assert s.solveset(specialized, x, domain=s.S.Complexes) == s.S.Complexes
    assert s.solve(expr.xreplace({r: s.S.One, a: s.S.One, m: s.S.One}), x)
