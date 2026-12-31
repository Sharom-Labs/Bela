"""`solve` returns only what solves the equations and the conditions."""

import pytest
from sympy_bela.sympy import (
    I,
    Or,
    Rational,
    asin,
    log,
    pi,
    reduce_inequalities,
    solve,
    sqrt,
    symbols,
)

x, y = symbols("x y")
r = symbols("r", real=True)


@pytest.mark.parametrize(
    "equation",
    [
        sqrt(x + y) + 2,
        (x + y) ** Rational(1, 3) + 2,
        asin(x + y) - 4,
        log(x + y) - 4 * I * pi,
    ],
)
def test_an_inverted_equation_of_a_linear_system(equation):
    # The inverse alone gives x + y = 4, which has solutions.
    assert solve([equation, x - y], [x, y]) == []


def test_one_wrong_inverse_of_two():
    assert solve([sqrt(x + y) - 2, sqrt(x - y) + 1], [x, y]) == []


def test_right_solutions_of_inverted_equations_stay():
    assert solve([sqrt(x + y) - 2, sqrt(x - y) - 1], [x, y]) == {
        x: Rational(5, 2),
        y: Rational(3, 2),
    }
    a = symbols("a")
    # Right for some `a`, so it isn't left out.
    assert solve([sqrt(x + y) - a, x - y], [x, y]) == {x: a**2 / 2, y: a**2 / 2}


@pytest.mark.parametrize("u", [x, r])
def test_a_condition_with_or(u):
    assert solve((u**2 - 4, (u > 1) | (u < -3)), u).as_set() == {2}
    assert solve([u**2 - 4, (u > 1) & (u < 3)], u).as_set() == {2}
    assert solve([(u > 1) | (u < -3), u**2 - 4], u).as_set() == {2}


@pytest.mark.parametrize("condition", [(r < 1) | (r > 2), (r < 3) & (r > 2)])
def test_reduce_one_condition(condition):
    assert reduce_inequalities(condition, r).as_set() == condition.as_set()
    assert reduce_inequalities([condition], r).as_set() == condition.as_set()


def test_reduce_nested_conditions():
    condition = Or(r > 5, (r > 0) & ((r < 1) | (r**2 < 4)))
    assert reduce_inequalities([condition, r < 6], r).as_set() == (condition & (r < 6)).as_set()
