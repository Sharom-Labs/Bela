"""Held rational relations retain their original finite domain."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("facts", [{}, {"real": True}])
@pytest.mark.parametrize("constant", [True, False])
def test_removed_pole_is_excluded_by_every_public_solver(facts, constant):
    x = s.Symbol("x", **facts)
    num = x - 2 if constant else (x - 2) * (x - 3) ** 2
    f = s.Mul(num, s.Pow(x - 2, -1, evaluate=False), evaluate=False)
    r = s.Gt(f, 0, evaluate=False)
    expected = s.S.Reals - (s.FiniteSet(2) if constant else s.FiniteSet(2, 3))
    for got in (
        s.solve_univariate_inequality(r, x, relational=False),
        s.solveset(r, x, domain=s.S.Reals),
    ):
        assert got == expected
    got = s.reduce_inequalities([r, s.Ge(x, 0)], x)
    for t in range(-1, 6):
        assert bool(got.subs(x, t)) == (t >= 0 and bool(expected.contains(t)))


def test_non_canceled_pole_and_double_root():
    x = s.Symbol("x", real=True)
    r = (x - 3) ** 2 / (x - 2) >= 0
    expected = s.Interval.open(2, s.oo)
    assert s.solve_univariate_inequality(r, x, relational=False) == expected
    assert s.solveset(r, x, domain=s.S.Reals) == expected
    assert s.reduce_inequalities(r, x) == s.Lt(2, x)
