"""Linear equations of the second order with rational coefficients: the hint
2nd_linear_kovacic. Most equations are from the collection of N. M. Abbasi
(https://www.12000.org). Every answer is put into its equation."""

import pytest
from sympy_bela.sympy import (
    Function,
    Integral,
    Order,
    Rational,
    Symbol,
    airyai,
    classify_ode,
    dsolve,
    exp,
    sqrt,
)

x = Symbol("x")
f = Function("f")
df = f(x).diff(x)
d2 = f(x).diff(x, 2)
HINT = "2nd_linear_kovacic"
POINTS = (Rational(3, 10), Rational(7, 5), Rational(23, 10))


def assert_solved(equation, solution, constants=2):
    """The equation holds, and the constants are independent."""
    symbols = [Symbol("C1"), Symbol("C2")][:constants]
    assert not solution.has(Integral, Order)
    values = dict(zip(symbols, (Rational(3, 7), Rational(5, 7))))
    rest = equation.subs(f(x), solution.rhs.subs(values)).doit()
    for point in POINTS:
        assert abs(complex(rest.subs(x, point).evalf(30))) < 1e-9
    if constants == 2:
        a, b = (solution.rhs.diff(c) for c in symbols)
        wronskian = a * b.diff(x) - b * a.diff(x)
        assert abs(complex(wronskian.subs(x, POINTS[0]).evalf())) > 1e-9


@pytest.mark.parametrize(
    "equation",
    [
        # one exponential, and the second solution by an integral
        d2 - (4 * x**2 + 6) * f(x),
        d2 - 2 * x * df + 8 * f(x),
        3 * d2 + x * df - 4 * f(x),
        x**4 * d2 + x * df + f(x),
        # two exponentials
        2 * x**2 * (3 * x + 2) * d2 + x * (11 * x + 4) * df - (1 - x) * f(x),
        x**2 * (4 - 2 * x) * d2 - x * (4 - x) * df + (3 - x) * f(x),
        # exponents that are conjugate at the zeros of x**2 + x + 1
        4 * x**2 * (x**2 + x + 1) * d2
        + 12 * x**2 * (x + 1) * df
        + (3 * x**2 + 3 * x + 1) * f(x),
        # a product of two solutions
        d2 - (1 / x - Rational(3, 16) / x**2) * f(x),
        # a forcing
        x**2 * d2 - 2 * x * df + (x**2 + 2) * f(x) - x**3,
        d2 - 2 * x * df + 8 * f(x) - 8 * x**4,
        d2 - (x**2 + 3) * f(x) - exp(x**2 / 2),
    ],
)
def test_solutions_in_closed_form(equation):
    assert_solved(equation, dsolve(equation, f(x), hint=HINT))


@pytest.mark.parametrize(
    "equation",
    [d2 - x * f(x), d2 - (x**2 + 2) * f(x), d2 - (x**3 + 1) * f(x)],
)
def test_no_solution_in_closed_form(equation):
    assert HINT not in classify_ode(equation, f(x))


def test_the_methods_of_before_come_first():
    assert dsolve(d2 - x * f(x)).rhs.has(airyai)
    assert dsolve(d2 + f(x)).rhs == dsolve(d2 + f(x), hint="default").rhs
    assert HINT not in classify_ode(d2 + f(x), f(x))
    assert HINT not in classify_ode(x**2 * d2 + x * df - f(x), f(x))


def test_initial_conditions():
    equation = d2 - (4 * x**2 + 6) * f(x)
    solution = dsolve(equation, ics={f(0): 0, df.subs(x, 0): 2})
    assert solution.rhs == 2 * x * exp(x**2)


def test_riccati_equation_through_its_linear_equation():
    equation = df - f(x) ** 2 + 4 * x**2 + 6
    assert_solved(equation, dsolve(equation), 1)


def test_a_square_root_of_a_parameter():
    a = Symbol("a", positive=True)
    equation = d2 + 2 * df / x - a * f(x)
    solution = dsolve(equation, f(x), hint=HINT).rhs
    assert solution.has(sqrt(a))
    assert_solved(equation.subs(a, 2), dsolve(equation, f(x), hint=HINT).subs(a, 2))


def test_short_particular_solution():
    equation = x**2 * d2 - 2 * x * df + (x**2 + 2) * f(x) - x**3
    solution = dsolve(equation).rhs
    assert solution.subs({"C1": 0, "C2": 0}) == x


@pytest.mark.parametrize(
    "equation, value, slope",
    [
        # The closed forms have an incomplete gamma function without a value at 0.
        (d2 - x**2 * df - 2 * x * f(x), 1, 2),
        (d2 - (x**4 + 2 * x) * f(x), 1, 0),
        (d2 + x**3 * df - x**2 * f(x), 1, 1),
        (d2 - (x**6 + 3 * x**2) * f(x), 1, 1),
    ],
)
def test_conditions_where_the_closed_form_has_no_value(equation, value, slope):
    solution = dsolve(equation, f(x), ics={f(0): value, df.subs(x, 0): slope}).rhs
    part = solution.removeO()
    assert part.subs(x, 0) == value
    assert part.diff(x).subs(x, 0) == slope
    if solution.has(Order):
        rest = equation.subs(f(x), part).doit().expand()
        assert all(rest.coeff(x, n) == 0 for n in range(4))
