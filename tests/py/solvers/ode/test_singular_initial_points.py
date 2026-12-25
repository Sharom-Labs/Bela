"""Initial conditions where a part of the general solution is singular or
vanishes, and the equations of Clairaut and d'Alembert."""

import pytest

from sympy_bela.sympy import (
    Derivative, Eq, Function, O, S, besselj, checkodesol, dsolve, log, nsolve, symbols,
)

x, C1, C2 = symbols("x C1 C2")
f = Function("f")
df, d2f = f(x).diff(x), f(x).diff(x, 2)


@pytest.mark.parametrize("power", [1, 2, 3])
def test_condition_that_every_solution_satisfies(power):
    assert dsolve(x * df - power * f(x), ics={f(0): 0}) == Eq(f(x), C1 * x**power)


def test_singular_part_has_no_share():
    bessel = x**2 * d2f + x * df + x**2 * f(x)
    assert dsolve(bessel, ics={f(0): 1}) == Eq(f(x), besselj(0, x))
    assert dsolve(x * d2f + df, ics={f(0): 1}) == Eq(f(x), 1)


def test_nonlinear_equation_of_second_order():
    solution = dsolve(d2f - 2 * f(x) ** 3, ics={f(0): 1, df.subs(x, 0): 1})
    assert not solution.free_symbols - {x}
    assert not solution.has(f(0))


def test_series_has_both_solutions():
    solution = dsolve(x * d2f + (1 - x) * df + 2 * f(x), f(x)).rhs
    assert solution.has(C1) and solution.has(C2) and solution.has(log)


@pytest.mark.parametrize("equation", [
    f(x) - x * df + df**2,
    f(x) - x * df + df**3,
    df**2 + x * df + f(x),
    df**2 - 2 * x * df + f(x),
], ids=str)
def test_clairaut_and_dalembert(equation):
    solutions = dsolve(equation, f(x))
    solutions = solutions if isinstance(solutions, list) else [solutions]
    assert solutions[0].has(C1)
    for solution in solutions:
        if solution.lhs != f(x):
            slope = -solution.lhs.diff(x).subs(df, 0) / solution.lhs.diff(f(x))
            left = equation.subs(df, slope)
            assert abs(left.subs(f(x), S(3) / 100).subs(x, 2).evalf()) < 1e-10
        else:
            assert equation.subs(f(x), solution.rhs).doit().simplify() == 0


def test_digits_of_a_multiple_root():
    assert abs(nsolve((x - 1) ** 3, x, 0) - 1) < 1e-14
    assert abs(nsolve((x**2 - 2) ** 2, x, 1) - 2**0.5) < 1e-14
