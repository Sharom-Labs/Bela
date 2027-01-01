import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("shifted", [False, True])
def test_solve_nested_sinh_does_not_drop_nonperiodic_inverse_branches(shifted):
    x = s.Symbol("x")
    n = s.Symbol("n", negative=True)
    expr = s.sinh(4 * s.exp(x) + (s.acos(-n) if shifted else 0))
    witness = s.log(10 * s.pi * s.I / 4)
    assert expr.subs({x: witness, n: -1}) == 0
    with pytest.raises(NotImplementedError, match="nested sinh/exponential"):
        s.solve(expr, x)
