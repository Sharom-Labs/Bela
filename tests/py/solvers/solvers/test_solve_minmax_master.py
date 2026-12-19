"""Pinned master's complete test_solve_maxmin, with its assertions intact."""

from sympy_bela.sympy import Eq, Max, Min, S, solve, sqrt, symbols

x, y = symbols("x y")


def test_solve_maxmin():
    variables = (x, y)
    system = [Eq(y, Max(x, -x)), Eq(y, 1)]
    assert solve(system, variables) == [(-1, 1), (1, 1)]
    system = [Eq(y, Min(x, -x)), Eq(y, 2 * x + 3)]
    assert solve(system, variables) == [(-3, -3)]
    system = [Eq(y, Max(x**2, x)), Eq(y, 10 * x + 17)]
    assert solve(system, variables) == [
        (5 - sqrt(42), 67 - 10 * sqrt(42)),
        (5 + sqrt(42), 10 * sqrt(42) + 67),
    ]
    system = [Eq(y, Max(3 * x, -(S(1) / 3) * x)), Eq(y, -(x**2) + 10)]
    assert solve(system, variables) == [(-3, 1), (2, 6)]
