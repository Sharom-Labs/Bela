"""Equations of the collection of N. M. Abbasi (https://www.12000.org) for which
dsolve gave a wrong answer or failed. Every answer is put into its equation."""

import pytest
from sympy_bela.sympy import (
    Eq,
    Function,
    LambertW,
    Order,
    Rational,
    Symbol,
    classify_ode,
    cos,
    csc,
    dsolve,
    exp,
    sin,
)

x = Symbol("x")
a, b = Symbol("a"), Symbol("b")
f = Function("f")
df = f(x).diff(x)


def assert_solved(equation, solution, constants, points=(1, 2, 3)):
    symbols = sorted(solution.free_symbols - {x}, key=str)
    assert len(symbols) == constants
    values = {s: Rational(3 + 2 * k, 7) for k, s in enumerate(symbols)}
    rest = equation.subs(f(x), solution.rhs.subs(values)).doit()
    for point in points:
        assert abs(complex(rest.subs(x, Rational(point, 5)).evalf())) < 1e-9


@pytest.mark.parametrize(
    "equation",
    [
        x * f(x).diff(x, 2) - (2 * x**2 + 1) * df,
        x**2 * f(x).diff(x, 2) - x * (x + 1) * df + f(x),
        x**3 * f(x).diff(x, 3) + x * exp(x) * df,
        x**2 * f(x).diff(x, 2) + x**2 * df + f(x) - x**2,
        x**2 * f(x).diff(x, 2) + x * cos(x) * df + f(x) - 1,
    ],
)
def test_a_variable_factor_is_no_euler_equation(equation):
    assert not [h for h in classify_ode(equation, f(x)) if "euler" in h]


@pytest.mark.parametrize("factor", [3, Symbol("a"), Symbol("a") + 1])
def test_a_constant_factor_is_an_euler_equation(factor):
    equation = x**2 * f(x).diff(x, 2) + factor * x * df + f(x)
    assert "nth_linear_euler_eq_homogeneous" in classify_ode(equation, f(x))


def test_second_order_equation_without_the_function():
    equation = x * f(x).diff(x, 2) - (2 * x**2 + 1) * df
    assert_solved(equation, dsolve(equation), 2)


@pytest.mark.parametrize("forcing", [sin(x), cos(2 * x)])
def test_one_primitive_for_both_places_of_the_integrating_factor(forcing):
    # exp(atanh(cos(2*x))) is outside of an integral, and its inverse inside.
    equation = df + 2 * f(x) * csc(2 * x) - forcing
    for hint in ("1st_exact", "1st_linear"):
        assert_solved(equation, dsolve(equation, f(x), hint=hint), 1)


def test_exact_equation_with_the_integral_of_a_sum_in_its_factor():
    equation = sin(2 * x) * df - 2 * f(x) - 2 * cos(x)
    for hint in ("1st_exact", "1st_linear"):
        assert_solved(equation, dsolve(equation, f(x), hint=hint), 1)


def test_a_constant_keeps_one_meaning_in_a_cubic_root():
    equation = 2 * x + (4 * x + f(x) - 6) * df - f(x)
    solutions = dsolve(equation, hint="linear_coefficients")
    assert len(solutions) == 3
    for solution in solutions:
        assert_solved(equation, solution, 1, (1, 2, 9))


def test_branches_of_lambertw_that_do_not_solve_the_equation():
    equation = (2 * f(x) - x) * df / f(x) ** 2 + (x * f(x) + 1) / f(x)
    found = [s for s in dsolve(equation) if s.rhs.has(LambertW)]
    assert found
    for solution in found:
        assert_solved(equation, solution, 1)


@pytest.mark.parametrize(
    "equation",
    [
        (f(x) - x * df) * (df - 1) - df,
        (3 * x + 5) * df**2 - (x + 3 * f(x)) * df + f(x),
    ],
)
def test_clairaut_equation_with_a_pole(equation):
    solutions = dsolve(equation)
    assert len(solutions) == 3
    assert_solved(equation, solutions[0], 1)
    for envelope in solutions[1:]:
        assert_solved(equation, envelope, 0)


def test_two_values_of_a_constant_for_the_same_solution():
    equation = f(x).diff(x, 2) - x * df**2
    solution = dsolve(equation, ics={f(0): 1, df.subs(x, 0): Rational(1, 2)})
    assert isinstance(solution, Eq)
    assert_solved(equation, solution, 0)
    assert solution.rhs.subs(x, 0) == 1
    assert solution.rhs.diff(x).subs(x, 0) == Rational(1, 2)


@pytest.mark.parametrize(
    "terms",
    [
        (2 * x**2 * (3 * x + 2), x * (11 * x + 4), x - 1),
        (x**2 * (4 - 2 * x), x * (x - 4), 3 - x),
    ],
)
def test_singular_points_that_are_not_those_of_a_hypergeometric_function(terms):
    p, q, r = terms
    equation = p * f(x).diff(x, 2) + q * df + r * f(x)
    hints = classify_ode(equation, f(x))
    assert "2nd_power_series_regular" in hints
    assert "2nd_hypergeometric" not in hints


@pytest.mark.parametrize("hint", ["default", "nth_order_reducible"])
def test_both_constants_of_a_solution_with_a_piecewise(hint):
    c = Symbol("c")
    equation = f(x).diff(x, 2) - c * (df**2 + 1) ** Rational(3, 2)
    found = dsolve(equation, f(x), hint=hint)
    for solution in found if isinstance(found, list) else [found]:
        assert solution.free_symbols == {x, c, Symbol("C1"), Symbol("C2")}


@pytest.mark.parametrize("terms", [5, 6, 8, 13])
@pytest.mark.parametrize(
    "q, r",
    [
        (0, -(a * x**2 + b * x)),
        (a * x, x**3 + b),
        (x**2 + a, b * x**2 - x + a),
        (a * b, 2),
    ],
)
def test_power_series_with_parameters(q, r, terms):
    """Also by the equation of the collection y'' = (a*x**2 + b*c*x)*y."""
    equation = f(x).diff(x, 2) + q * df + r * f(x)
    hint = "2nd_power_series_ordinary"
    solution = dsolve(equation, f(x), hint=hint, n=terms).rhs
    assert solution.getO() == Order(x**terms)
    assert solution.free_symbols == {x, a, b, Symbol("C1"), Symbol("C2")}
    rest = equation.subs(f(x), solution.removeO()).doit().expand()
    assert all(rest.coeff(x, k) == 0 for k in range(terms - 2))


@pytest.mark.parametrize("terms", [3, 6, 9])
@pytest.mark.parametrize("point", [0, 1, -2, Rational(1, 2)])
@pytest.mark.parametrize(
    "p, q, r",
    [
        (1, 0, -x),
        (1, 2 * x, 1),
        (x + 3, x**2, 1 - x),
        (1, x, exp(x)),
        (1, sin(x), x),
        (a, x, b),
    ],
)
def test_power_series_at_a_point(p, q, r, point, terms):
    equation = p * f(x).diff(x, 2) + q * df + r * f(x)
    hint = "2nd_power_series_ordinary"
    solution = dsolve(equation, f(x), hint=hint, x0=point, n=terms).rhs
    assert solution.getO() == Order((x - point) ** terms, (x, point))
    assert solution.free_symbols == equation.free_symbols | {Symbol("C1"), Symbol("C2")}
    rest = equation.subs(f(x), solution.removeO()).doit()
    for k in range(terms - 2):
        assert rest.diff(x, k).subs(x, point).expand() == 0


@pytest.mark.parametrize("point", [0, 1])
def test_power_series_meets_its_initial_conditions(point):
    equation = f(x).diff(x, 2) + x * df + exp(x) * f(x)
    data = {f(point): 2, df.subs(x, point): 3}
    hint = "2nd_power_series_ordinary"
    solution = dsolve(equation, f(x), hint=hint, x0=point, ics=data).rhs.removeO()
    assert solution.free_symbols == {x}
    assert solution.subs(x, point) == 2
    assert solution.diff(x).subs(x, point) == 3


@pytest.mark.parametrize("number", [0.75, 0.25])
def test_regular_series_with_floating_point_numbers(number):
    """Equation 11136 of the collection has 3/4: the exponents differ by 2."""
    equation = x**2 * f(x).diff(x, 2) + 2 * x**2 * df + (x - number) * f(x)
    exact = equation.subs(number, Rational(number))
    solution = dsolve(equation, f(x), hint="2nd_power_series_regular").rhs
    rest = exact.subs(f(x), solution.removeO()).doit()
    values = {Symbol("C1"): 2, Symbol("C2"): 3}
    small, smaller = (
        abs(rest.subs(values).subs(x, Rational(1, k)).evalf(30)) for k in (10, 20)
    )
    # The rest is of the order of x**5 or less.
    assert smaller < small / 2**4.5


def test_regular_series_refuses_conditions_that_it_cannot_meet():
    equation = x * f(x).diff(x, 2) + df + x * f(x)
    data = {f(1): 1, df.subs(x, 1): 0}
    with pytest.raises(NotImplementedError):
        dsolve(equation, f(x), hint="2nd_power_series_regular", ics=data)
    solution = dsolve(equation, f(x), ics=data).rhs
    assert solution.free_symbols == {x}
    assert abs(solution.subs(x, 1).evalf() - 1) < 1e-10
    assert abs(solution.diff(x).subs(x, 1).evalf()) < 1e-10
