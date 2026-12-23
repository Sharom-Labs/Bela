"""Riccati equations without rational solutions, through their linear equation.

No equation may be reported to have no solutions because none was found.
"""

import pytest

from sympy_bela.sympy import (
    Derivative, Eq, Function, Rational, dsolve, exp, symbols,
)

x, a, b, C1 = symbols("x a b C1")
f = Function("f")


def residual(rhs, value, constants):
    """How far `value` is from solving f' = rhs(x, f), by complex steps."""
    value = value.subs(constants)
    step = Rational(1, 1000)
    worst = 0
    for at in (Rational(3, 10), Rational(7, 5)):
        # A fourth-order central difference.
        def here(shift):
            return complex(value.subs(x, at + shift * step).evalf(30))

        slope = (here(-2) - 8 * here(-1) + 8 * here(1) - here(2)) / (12 * float(step))
        wanted = complex(rhs.subs({f(x): value}).subs(constants).subs(x, at).evalf(30))
        worst = max(worst, abs(slope - wanted) / max(1, abs(wanted)))
    return worst


RIGHT_SIDES = [
    f(x) ** 2 + x,
    f(x) ** 2 + x**2,
    f(x) ** 2 - x**2,
    f(x) ** 2 - x**2 + 1,
    f(x) ** 2 + x + 1,
    f(x) ** 2 + x**2 + 1,
    f(x) ** 2 + a * x + b,
    a * f(x) ** 2 + b * x**2,
    f(x) ** 2 + exp(x),
    f(x) ** 2 + f(x) + x,
    x * f(x) ** 2 + x**2,
    f(x) ** 2 + x**3,
    f(x) ** 2 + 1 / x,
    f(x) ** 2 + x ** (-4),
]


@pytest.mark.parametrize("rhs", RIGHT_SIDES, ids=str)
def test_general_solution(rhs):
    solution = dsolve(Eq(f(x).diff(x), rhs), f(x))
    assert solution.lhs == f(x)
    assert C1 in solution.rhs.free_symbols
    assert not solution.has(Derivative)
    values = {a: Rational(4, 5), b: Rational(3, 2)}
    for constant in (Rational(1, 3), Rational(-7, 4)):
        assert residual(rhs, solution.rhs, {**values, C1: constant}) < 1e-5


@pytest.mark.parametrize("rhs, at, start", [
    (f(x) ** 2 + x, 0, 0),
    (f(x) ** 2 + x**2, 0, 1),
    (f(x) ** 2 + x**2, 0, 0),
    (f(x) ** 2 + x, 1, Rational(1, 2)),
])
def test_initial_value(rhs, at, start):
    solution = dsolve(Eq(f(x).diff(x), rhs), f(x), ics={f(at): start})
    assert C1 not in solution.rhs.free_symbols
    assert abs(complex(solution.rhs.limit(x, at).evalf()) - float(start)) < 1e-12
    assert residual(rhs, solution.rhs, {}) < 1e-5


def test_unsolved_is_not_reported_as_without_solutions():
    equation = Eq(f(x).diff(x), f(x) ** 2 + 1 + 1 / x)
    for hint in ("default", "1st_rational_riccati"):
        try:
            solution = dsolve(equation, f(x), hint=hint)
        except NotImplementedError:
            continue
        assert solution != []


def test_polynomial_solution_without_poles():
    # f = x solves it.
    equation = f(x).diff(x) - f(x) ** 2 + x**2 - 1
    solution = dsolve(equation, f(x))
    assert solution.rhs.subs(x, Rational(1, 3)).has(C1)
    assert residual(f(x) ** 2 - x**2 + 1, solution.rhs, {C1: 2}) < 1e-5
