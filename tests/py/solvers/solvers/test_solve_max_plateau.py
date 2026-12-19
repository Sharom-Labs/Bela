import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("exponent", [1, -1])
def test_solve_does_not_return_an_incomplete_max_plateau(exponent):
    x, y = s.symbols("x y")
    floor = -s.Rational(5, 6)
    expression = y ** s.Rational(exponent, 2) + s.Max(floor, x)
    with pytest.raises(NotImplementedError, match="Max plateau"):
        s.solve(expression, x)
    specialized = expression.subs(y, (-floor) ** (2 * exponent))
    assert s.solveset(specialized, x, domain=s.S.Reals) == s.Interval(-s.oo, floor)
