"""Nonlinear equations of the second order that a change of variables reduces to
the first order: the hint 2nd_nonlinear_reducible. Most equations are from the
collection of N. M. Abbasi (https://www.12000.org). Every answer is put into its
equation."""

import pytest
from sympy_bela.sympy import (
    Eq,
    Function,
    Integral,
    Rational,
    Symbol,
    classify_ode,
    dsolve,
    exp,
    sin,
    sqrt,
    tanh,
)

x = Symbol("x")
f = Function("f")
y = f(x)
df = y.diff(x)
d2 = y.diff(x, 2)
HINT = "2nd_nonlinear_reducible"
VALUES = {"C1": Rational(7, 5), "C2": Rational(3, 7)}


def residuals(equation, solution):
    """What is left of the equation at some points."""
    p, u = Symbol("p"), Symbol("u")
    if solution.lhs == y:
        first = solution.rhs.subs(VALUES).diff(x)
        rest = equation.subs(y, solution.rhs.subs(VALUES)).doit()
        assert first != 0
    else:
        # The derivatives of the function that the relation defines.
        relation = (solution.lhs - solution.rhs).subs(VALUES).doit().subs(y, u)
        first = -relation.diff(x) / relation.diff(u)
        second = first.diff(x) + first.diff(u) * first
        rest = equation.subs(d2, second).subs(df, p).subs(y, u).subs(p, first)
    return [
        abs(complex(rest.subs({x: a, u: b}).evalf(30)))
        for a, b in (
            (Rational(3, 10), Rational(7, 5)),
            (Rational(7, 5), Rational(23, 10)),
            (Rational(23, 10), Rational(5, 3)),
        )
    ]


def assert_solved(equation, solutions):
    for solution in solutions if isinstance(solutions, list) else [solutions]:
        if solution == Eq(y, Symbol("C1")):
            assert equation.subs(y, Symbol("C1")).doit() == 0
            continue
        assert sum(r < 1e-9 for r in residuals(equation, solution)) >= 2, solution


@pytest.mark.parametrize(
    "equation",
    [
        # without x
        y * d2 - df**2 - 1,
        d2 - 2 * y * df,
        y * d2 + df**2 - y * df,
        d2 + exp(-y) * df,
        # homogeneous in y
        y * d2 - 2 * df**2 - y**2,
        3 * y * d2 - 2 * df**2 - 36 * y**2,
        x * y * d2 + x * df**2 - 3 * y * df,
        # without y
        d2 + 2 * x * df**2,
        # the same after a change of the scales of x and y
        x**2 * d2 + x * df - 2 * x * y * df,
        x**3 * d2 - (x * df - y) ** 2,
        # the derivative of one of the first order
        x * (x * y + 1) * d2 + x**2 * df**2 + (4 * x * y + 2) * df + y**2 + 1,
    ],
)
def test_general_solutions(equation):
    solutions = dsolve(equation, y)
    text = str(solutions)
    assert "C1" in text and "C2" in text and "Integral" not in text
    assert_solved(equation, solutions)


@pytest.mark.parametrize(
    "equation, value, slope, solution",
    [
        (d2 + 2 * y * df, 0, 1, tanh(x)),
        (y * d2 - 2 * df**2, 1, 1, 1 / (1 - x)),
        (y * d2 + df**2, 1, Rational(1, 2), sqrt(1 + x)),
        # a constant one
        (d2 + df**2 + 2 * y**3 - 2 * y, 1, 0, 1),
    ],
)
def test_initial_conditions(equation, value, slope, solution):
    found = dsolve(equation, ics={f(0): value, df.subs(x, 0): slope}).rhs
    for point in (Rational(1, 5), Rational(2, 5)):
        assert abs(complex((found - solution).subs(x, point).evalf())) < 1e-9


def test_a_point_without_a_unique_branch():
    # y' = -sqrt(...) and y' = sqrt(...) both meet y(0) = 1.
    equation = y * d2 - y**2 - 2 * df**2
    conditions = {f(0): 1, df.subs(x, 0): sqrt(3)}
    found = dsolve(equation, ics=conditions).rhs
    assert found.subs(x, 0).simplify() == 1
    assert abs(complex(found.diff(x).subs(x, 0).evalf()) - 3**0.5) < 1e-9
    assert_solved(equation, Eq(y, found))


def test_constant_solutions_are_kept():
    # The reduction divides by y'.
    solutions = dsolve(d2 + exp(-y) * df, y)
    assert Eq(y, Symbol("C1")) in solutions


def test_parameters_have_no_special_values():
    a = Symbol("a")
    solutions = dsolve(d2 - a * y * df, y)
    assert "nan" not in str(solutions)
    assert_solved(
        (d2 - a * y * df).subs(a, 2),
        [
            s.subs(a, 2)
            for s in (solutions if isinstance(solutions, list) else [solutions])
        ],
    )


def test_the_variable_of_an_integral():
    equation = x * d2 - x**2 * df**2 + y**2 + 2 * df
    solution = dsolve(equation, y)
    (integral,) = solution.lhs.atoms(Integral)
    ((variable, value),) = integral.limits
    assert variable.is_Symbol and value == x * y
    assert_solved(equation, solution)


def test_an_integral_that_is_not_elementary():
    solutions = dsolve(d2 - exp(y) - y, y)
    assert all(s.lhs.has(Integral) for s in solutions)


def test_the_hint_is_a_last_resort():
    assert classify_ode(y * d2 - df**2 - 1, y) == (HINT,)
    assert classify_ode(d2 - exp(y), y)[0] != HINT
    assert HINT not in classify_ode(d2 + y, y)
    assert HINT not in classify_ode(d2 - sin(x * y), y)
    with pytest.raises(NotImplementedError):
        dsolve(d2 - sin(x * y), y)
