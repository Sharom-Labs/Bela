"""Solving p*Abs(q) + r = 0 keeps the poles of p and r out of the solution set."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")


@pytest.mark.parametrize(
    ("f", "expected"),
    [
        (s.Abs(x) / x - 1, s.Interval.open(0, s.oo)),
        (s.Abs(x - 1) / (x - 1) - 1, s.Interval.open(1, s.oo)),
        (s.Abs(x) / x**2 - 1 / x, s.Interval.open(0, s.oo)),
        (
            s.Abs(x**2 - 1) / (x**2 - 1) - 1,
            s.Union(s.Interval.open(-s.oo, -1), s.Interval.open(1, s.oo)),
        ),
        (s.Abs(x - 1) / (x - 1) + s.Abs(x) / x, s.Interval.open(0, 1)),
    ],
)
def test_abs_quotient_solution_set_excludes_poles(f, expected):
    sol = s.solveset(f, x, s.S.Reals)
    assert sol == expected
    # Sampled points agree with the equation wherever it is defined.
    for k in range(-12, 13):
        t = s.Rational(k, 4)
        value = f.subs(x, t)
        assert bool(sol.contains(t)) == (value.is_finite is True and value == 0), t


@pytest.mark.parametrize(
    ("rel", "expected"),
    [
        (s.Abs(x) / x > 0, s.Interval.open(0, s.oo)),
        (s.Abs(x) / x >= 1, s.Interval.open(0, s.oo)),
        (s.Abs(x) / x < 0, s.Interval.open(-s.oo, 0)),
    ],
)
def test_reduce_inequalities_with_abs_quotient_excludes_pole(rel, expected):
    assert s.reduce_inequalities(rel, x).as_set() == expected
