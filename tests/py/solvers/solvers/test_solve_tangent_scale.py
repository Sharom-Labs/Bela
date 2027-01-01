import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("degree", [3, 4])
@pytest.mark.parametrize("rational_scale", [False, True])
def test_solve_tangent_with_a_vanishing_scale(degree, rational_scale):
    x = s.Symbol("x")
    k = s.Symbol("k", integer=True)
    r = s.Symbol("r", real=True)
    m = s.Symbol("m", integer=True, **({"nonnegative": True} if rational_scale else {}))
    expr = s.tan((x**degree + k) * (k + (m / r if rational_scale else m)))
    with pytest.raises(NotImplementedError, match="vanishing tangent scale"):
        s.solve(expr, x)
    assert s.solveset(expr.xreplace({k: -1, r: 1, m: 1}), x) == s.S.Complexes
