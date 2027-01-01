import pytest
import sympy_bela.sympy as s


def test_solve_affine_log_checks_the_zero_slope_case():
    x, y, r = s.symbols("x y r")
    expr = x * (y + s.S.Half + r) + s.log(x - s.S.Half)
    with pytest.raises(NotImplementedError, match="separate zero and nonzero slopes"):
        s.solve(expr, x)
    specialized = expr.xreplace({r: s.S.Zero, y: -s.S.Half})
    assert s.solveset(specialized, x, domain=s.S.Complexes) == s.FiniteSet(
        s.Rational(3, 2)
    )
