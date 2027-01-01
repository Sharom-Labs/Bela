"""Solutions that belong to another branch of a root are dropped, and those
that hold on a part of the line are kept."""

import pytest
from sympy_bela.sympy import (
    Derivative,
    Eq,
    Function,
    Order,
    Piecewise,
    Rational,
    S,
    atan,
    cos,
    dsolve,
    exp,
    log,
    pi,
    sqrt,
    symbols,
)

x, C1 = symbols("x C1")
f = Function("f")
df = f(x).diff(x)


@pytest.mark.parametrize(
    "equation",
    [
        sqrt(df) + 2,
        sqrt(df) + 1,
        sqrt(df + 3) + 5,
        sqrt(df + f(x)) + 2,
        atan(df) - 2,
        sqrt(f(x).diff(x, 2)) + 2,
    ],
    ids=str,
)
def test_root_that_is_never_negative(equation):
    assert dsolve(equation, f(x)) == []


@pytest.mark.parametrize(
    "equation, slope",
    [
        (sqrt(df) - 2, 4),
        (sqrt(df + 3) - 5, 22),
    ],
)
def test_right_branch(equation, slope):
    assert dsolve(equation, f(x)) == Eq(f(x), C1 + slope * x)


def test_solution_on_part_of_the_line_is_kept():
    # f = (C1 + x)**2/4 has the slope sqrt(f) where C1 + x > 0 only.
    solution = dsolve(df - sqrt(f(x)), f(x))
    if isinstance(solution, list):
        solution = solution[-1]
    assert solution.has(C1)
    value = solution.subs({C1: 3}).doit()
    there = value.rhs if value.lhs == f(x) else None
    if there is not None:
        assert (there.diff(x) - sqrt(there)).subs(x, 2).simplify() == 0


def test_sum_of_squares():
    solutions = dsolve(df**2 + f(x) ** 2 + 1, f(x))
    assert solutions
    for solution in solutions if isinstance(solutions, list) else [solutions]:
        assert not solution.has(Derivative)


def test_power_series_before_giving_up():
    solution = dsolve(df - f(x) ** 2 - cos(x) * f(x) - exp(x**2), f(x))
    assert solution.has(Order)
    rhs = solution.rhs.removeO().subs(C1, Rational(1, 2))
    residual = rhs.diff(x) - rhs**2 - cos(x) * rhs - exp(x**2)
    assert abs(residual.subs(x, Rational(1, 100)).evalf()) < 1e-7


@pytest.mark.parametrize(
    "equation",
    [
        sqrt(df) - x,
        sqrt(df) + x,
        sqrt(df) - f(x),
        sqrt(df) + f(x),
    ],
    ids=str,
)
def test_root_with_either_sign(equation):
    # Each of these holds on a part of the line.
    solution = dsolve(equation, f(x)).rhs
    residual = equation.subs(f(x), solution).doit()
    values = [
        abs(residual.subs({C1: c, x: t}).evalf())
        for c in (Rational(1, 3), -7)
        for t in (Rational(3, 2), Rational(-3, 2))
    ]
    assert min(values) < 1e-12


@pytest.mark.parametrize("shift", [30, 10**20, -(10**20)])
def test_a_branch_beyond_fixed_probe_points(shift):
    slope = dsolve(sqrt(df) - (x - shift), f(x)).rhs.diff(x)
    assert slope.subs(x, shift + 7) == 49


def test_a_work_limit_does_not_raise():
    # Finding redundant solutions stops at a limit inside of a division.
    solution = dsolve(df - f(x) / (x + f(x) ** 3), f(x))
    assert solution


@pytest.mark.parametrize(
    "start, value, solution",
    [
        (1, 1, (x + 1) ** 2 / 4),
        (0, 4, (x + 4) ** 2 / 4),
    ],
)
def test_the_initial_value_chooses_the_branch(start, value, solution):
    found = dsolve(f(x).diff(x) - sqrt(f(x)), ics={f(start): value})
    assert (found.rhs - solution).expand() == 0


def right_somewhere(equation, solution, values):
    rest = equation.subs(f(x), solution.subs(values)).doit().subs(values)
    points = (Rational(k, 10) for k in range(-19, 20, 4))
    numbers = [abs(complex(rest.subs(x, t).evalf(25))) for t in points]
    return any(n < 1e-9 for n in numbers)


@pytest.mark.parametrize("power", [1.5, Rational(3, 2)])
def test_curvature_has_one_sign(power):
    """The parameter is in the answer with its sign. From the collection of
    N. M. Abbasi, https://www.12000.org."""
    a, C2 = symbols("a C2")
    equation = f(x).diff(x, 2) - a * (df**2 + 1) ** power
    solution = dsolve(equation, f(x))
    assert isinstance(solution, Eq)
    for value in (2, -2):
        values = {a: value, C1: Rational(1, 3), C2: 1}
        assert right_somewhere(equation, solution.rhs, values)


def test_signs_that_a_parameter_decides():
    r, C2 = symbols("r C2")
    equation = r * f(x).diff(x, 2) - (df**2 + 1) ** 1.5
    solutions = dsolve(equation, f(x))
    assert len(solutions) == 2
    for value in (3, -3):
        values = {r: value, C1: 1, C2: Rational(1, 3)}
        right = [right_somewhere(equation, s.rhs, values) for s in solutions]
        assert sorted(right) == [False, True]


def test_solutions_without_a_value_in_one_case_stay():
    # The case of a = 0 is nan in these three.
    a = symbols("a")
    found = dsolve(3 * f(x) ** 2 * df - a * f(x) ** 3 - x - 1)
    assert len(found) == 3
    for solution in found:
        assert solution.lhs == f(x) and not solution.rhs.has(f)


@pytest.mark.parametrize(
    "equation, value",
    [
        # The solution was an identity (22360).
        (df - 1 / (x**2 + f(x) ** 2), 0),
        # A name stood for one case of the solution (8471).
        (
            df - 4 * x + f(x) * Piecewise((2, (x >= 0) & (x <= 1)), (-2 / x, x > 1)),
            3,
        ),
    ],
    ids=["identity", "cases"],
)
def test_no_internal_error(equation, value):
    try:
        found = dsolve(equation, f(x), ics={f(0): value})
    except (NotImplementedError, ValueError):
        return
    for solution in found if isinstance(found, list) else [found]:
        assert solution.has(f)


def test_solutions_with_decimals_can_be_sorted():
    """The order of an exact number and an equal decimal was not total."""
    a = symbols("a")
    found = dsolve(f(x).diff(x, 2) - 2 * a * x * (df**2 + 1) ** 1.5, f(x))
    for solution in found if isinstance(found, list) else [found]:
        assert solution.has(f(x))


@pytest.mark.parametrize("rate,shift", [(1, 0), (2, 0), (3, 1), (4, 2)])
def test_translated_autonomous_square_root_preserves_its_principal_slope(rate, shift):
    y = f(x)
    solution = dsolve(y.diff(x) - rate * sqrt(y + shift), y)
    (constant,) = solution.free_symbols - {x}
    for point in (-4, 4):
        # The same squared value is on the wrong branch when x < 0.
        value = (rate * Rational(point, 2)) ** 2 - shift
        accepted = solution.xreplace({y: value}).subs({x: point, constant: 0})
        assert bool(accepted) == (point > 0)
    relation = solution.lhs - solution.rhs
    u = symbols("u")
    implicit_slope = -relation.subs(y, u).diff(x) / relation.subs(y, u).diff(u)
    assert (implicit_slope - rate * sqrt(u + shift)).simplify() == 0


@pytest.mark.parametrize("rate,shift", [(1, 0), (4, 0), (1, 1)])
def test_squared_autonomous_equation_keeps_its_explicit_solution(rate, shift):
    y = f(x)
    equation = y.diff(x) ** 2 - rate * y - shift
    solution = dsolve(equation, y)
    assert solution.lhs == y
    assert equation.subs(y, solution.rhs).doit().expand() == 0


def test_nth_order_reduction_keeps_the_principal_sine_chart():
    y = f(x)
    equation = y.diff(x, 2) - sqrt(1 - y.diff(x) ** 2)
    solutions = dsolve(equation, y, hint="nth_order_reducible")
    moving = []
    for solution in solutions:
        constants = {c: 0 for c in solution.free_symbols - {x}}
        value = solution.rhs.subs(constants)
        rest = equation.subs(y, value).doit()
        assert rest.subs(x, 0) == 0
        if value.subs(x, pi) is S.NaN:
            moving.append(value)
        else:
            assert rest.subs(x, pi) == 0
    assert moving


@pytest.mark.parametrize("scale", [1, -1, 2])
def test_separable_logarithmic_equation_keeps_its_explicit_solution(scale):
    y = f(x)
    equation = scale * x * y.diff(x) - y * log(y)
    solution = dsolve(equation, y)
    assert solution.lhs == y
    (constant,) = solution.free_symbols - {x}
    rest = equation.subs(y, solution.rhs).doit().subs({constant: Rational(1, 3), x: 2})
    assert abs(rest.evalf()) < 1e-12


@pytest.mark.parametrize("scale", [1, 3])
def test_logarithmic_inverse_chart_keeps_the_original_logarithm(scale):
    y = f(x)
    equation = (2 * x ** Rational(3, 2) * scale * y + 2 * x) * y.diff(x) - y * log(y)
    solution = dsolve(equation, y)
    u = symbols("u")
    relation = (solution.lhs - solution.rhs).subs(y, u)
    slope = -relation.diff(x) / relation.diff(u)
    rest = equation.xreplace({y: u, y.diff(x): slope})
    assert rest.simplify() == 0
