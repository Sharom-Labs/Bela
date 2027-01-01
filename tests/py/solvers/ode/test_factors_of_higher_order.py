"""Linear equations of an order above two, solved by a factor of the first
order on the right or on the left. Numbers in brackets are those of the
collection of N. M. Abbasi, https://www.12000.org."""

import pytest
from sympy_bela.sympy import (
    Eq,
    Function,
    Matrix,
    Rational,
    Symbol,
    cos,
    dsolve,
    exp,
    sin,
)

x = Symbol("x")
y = Function("y")(x)
CONSTANTS = [Rational(7, 5), Rational(3, 7), Rational(5, 4), Rational(-2, 3)]
POINTS = [Rational(3, 10), Rational(7, 5), Rational(23, 10)]


def d(n):
    return y.diff(x, n)


def assert_solved(equation, order):
    solution = dsolve(equation, y)
    assert solution.lhs == y
    constants = sorted(solution.rhs.free_symbols - {x}, key=str)
    assert len(constants) == order
    # Independent: no combination of the parts is zero.
    parts = [solution.rhs.diff(c) for c in constants]
    rows = [
        [p.subs(x, 1 + Rational(k, 3)).evalf() for p in parts] for k in range(order)
    ]
    assert abs(complex(Matrix(rows).det())) > 1e-12
    value = solution.rhs.subs(dict(zip(constants, CONSTANTS)))
    left = equation.subs(y, value).doit()
    for point in POINTS:
        assert abs(complex(left.subs(x, point).evalf())) < 1e-8, solution
    return solution.rhs


@pytest.mark.parametrize(
    "equation, order",
    [
        # With a right factor: (14216), (14869), (12783).
        (x * d(3) - d(2) - x * d(1) + y + x**2 - 1, 3),
        (
            x**3 * d(3)
            - x**2 * (x + 3) * d(2)
            + 2 * x * (x + 3) * d(1)
            - 2 * (x + 3) * y,
            3,
        ),
        (
            x**2 * (x + 3) * d(3) - 3 * x * (x + 2) * d(2) + 6 * (x + 1) * d(1) - 6 * y,
            3,
        ),
        # Exact (14233).
        ((x**3 + 1) * d(3) + 9 * x**2 * d(2) + 18 * x * d(1) + 6 * y, 3),
        (x**2 * d(4) + 8 * x * d(3) + 12 * d(2), 4),
    ],
)
def test_factors_of_the_first_order(equation, order):
    assert_solved(equation, order)


def test_the_short_form_of_two_factors():
    # (6697): x**2 is a solution, and x**2 + 2 belongs to a left factor.
    equation = (x**2 + 2) * d(3) - 2 * x * d(2) + (x**2 + 2) * d(1) - 2 * x * y
    solution = assert_solved(equation, 3)
    assert solution.has(sin(x)) and solution.has(cos(x))


def test_initial_conditions():
    equation = x * d(3) - d(2) - x * d(1) + y
    conditions = {
        y.subs(x, 1): 1 + exp(1),
        y.diff(x).subs(x, 1): 1 + exp(1),
        y.diff(x, 2).subs(x, 1): exp(1),
    }
    solution = dsolve(equation, y, ics=conditions)
    assert (solution.rhs - x - exp(x)).simplify() == 0


def test_both_solutions_through_a_point():
    solutions = dsolve(Eq(y.diff(x) ** 2, y), y, ics={y.subs(x, 0): 1})
    assert {s.rhs.expand() for s in solutions} == {
        x**2 / 4 + x + 1,
        x**2 / 4 - x + 1,
    }


@pytest.mark.parametrize(
    "equation",
    [
        # Products of two Airy functions, and a hypergeometric series.
        d(3) + 2 * x * d(1) + y,
        d(3) + x * y,
    ],
)
def test_without_such_a_factor(equation):
    try:
        solution = dsolve(equation, y)
    except NotImplementedError:
        return
    assert solution.rhs.has(x)


def test_an_equation_of_a_very_high_order():
    # The binomials of its adjoint equation don't fit in 64 bits.
    try:
        solution = dsolve(x * d(70) + d(1) + x**2 * y, y)
    except NotImplementedError:
        return
    assert solution.rhs.has(x)
