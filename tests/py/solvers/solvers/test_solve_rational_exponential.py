"""An exponential with a rational base beside a linear term."""

import pytest
import sympy_bela.sympy as s

X = s.Symbol("x", real=True)


@pytest.mark.parametrize(
    "equation, exact, count",
    [
        (s.Rational(2, 3) ** X - X - 1, 0, 1),
        (s.Rational(2, 3) ** X + X - 1, 0, 2),
        (s.Rational(1, 2) ** X + X - 2, -2, 2),
        (s.Rational(3, 2) ** (2 * X + 1) - X - s.Rational(3, 2), -s.S.Half, 2),
        (s.Rational(2, 3) ** X - X - 2, None, 1),
        (s.Rational(1, 2) ** X + X + 2, None, 0),
    ],
)
def test_all_real_roots_are_given_and_a_rational_one_exactly(equation, exact, count):
    roots = s.solve(equation, X)
    assert len(roots) == count
    assert exact is None or exact in roots
    for root in roots:
        assert abs(equation.subs(X, root).evalf(30)) < 1e-20
