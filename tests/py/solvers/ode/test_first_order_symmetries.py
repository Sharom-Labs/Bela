"""Equations of the first order that dsolve solves by symmetries, straight lines,
integrating factors, and particular solutions when its other methods give nothing or
only a power series. The equations with a number are from the collection of
N. M. Abbasi (https://www.12000.org). Every answer is put into its equation."""

import pytest
from sympy_bela.sympy import (
    Eq,
    Function,
    I,
    Integral,
    O,
    Piecewise,
    Rational,
    cos,
    dsolve,
    exp,
    log,
    preorder_traversal,
    sin,
    sqrt,
    symbols,
    tan,
    zoo,
)

x, C1 = symbols("x C1")
a, b, m = symbols("a b m")
f = Function("f")
y = f(x)
p = y.diff(x)
VALUES = {C1: Rational(7, 5), a: Rational(5, 4), b: Rational(7, 4), m: Rational(3, 2)}


def is_solution(equation, solution):
    """Whether the equation is zero at one of some points, for one sign of the
    constant and of the parameters: a root can belong to another branch. An integral
    can have any value, for its derivatives are taken before."""
    at_y, at_p = symbols("at_y at_p")
    jet = equation.subs(p, at_p).subs(y, at_y)
    if solution.lhs == y:
        rest = jet.subs({at_p: solution.rhs.diff(x), at_y: solution.rhs})
    else:
        relation = (solution.lhs - solution.rhs).subs(y, at_y)
        rest = jet.subs(at_p, -relation.diff(x) / relation.diff(at_y))
    while rest.has(Integral):
        inner = next(e for e in preorder_traversal(rest) if isinstance(e, Integral))
        rest = rest.xreplace({inner: Rational(5, 7)})
    for sign in (1, -1):
        values = {k: sign * v for k, v in VALUES.items()}
        for point in (Rational(3, 10), Rational(17, 10), Rational(-13, 10)):
            left = rest.subs(values).subs({x: point, at_y: Rational(9, 7)}).evalf(25)
            if left.is_number and abs(complex(left)) < 1e-9:
                return True
    return False


def solved(equation, **options):
    found = dsolve(equation, y, **options)
    found = found if isinstance(found, list) else [found]
    assert any(s.has(C1) for s in found)
    assert not any(s.has(O) for s in found)
    for solution in found:
        assert is_solution(equation, solution), solution
    return found


@pytest.mark.parametrize(
    "equation",
    [
        # translations and scalings
        2 * exp(2 * x - 2 * y) * p - exp(2 * x - 2 * y) + 4 * p**2,  # 5445
        p - (x + y + 1) ** 6 - 1,
        p - 2 * x**2 * sin(y / x) ** 2 - y / x,  # 10173
        5 * x * y + (3 * x**2 - 7 * x * y**2) * p - 3 * y**3,  # 14080
        # rotations
        x + y * p + (x * p - y) / (x**2 + y**2),  # 20239
    ],
)
def test_symmetries(equation):
    solved(equation)


def test_two_slopes_without_an_integral():
    equation = x * p**2 + y * p - x**2  # 11716
    assert not any(s.has(Integral) for s in solved(equation))


@pytest.mark.parametrize(
    "equation, envelopes",
    [
        (x * p - y + sqrt(p**2 + 1), 1),  # 20436
        (b**2 + 2 * x * y * p + (a**2 - x**2) * p**2 - y**2, 2),  # 20494
        ((x * p - y) ** 2 - p**2 - 1, 2),  # 14110
        (p**2 - x * p + y, 1),
    ],
)
def test_straight_lines_and_their_envelope(equation, envelopes):
    found = solved(equation)
    assert sum(not s.has(C1) for s in found) >= envelopes


def test_straight_lines_in_other_coordinates():
    # The squares of x and y (5602).
    solved(a**2 * x + x * y**2 * p**2 - y**3 * p)


def test_no_curve_without_a_value():
    # x**2 + y**2 is zero on y = I*x, where the equation has no value.
    found = solved(x + y * p + (x * p - y) / (x**2 + y**2))
    assert not any(s.lhs == y and (s.rhs**2 + x**2).expand() == 0 for s in found)


@pytest.mark.parametrize(
    "equation, special",
    [
        (p - (x**2 * log(x) * (1 + 7 * y**2 / x**2) + y / x), None),
        (x * p - y - x * tan(y / x) * cos(x), 0),
        (p - 1 - log(x) * ((y - x) ** 4 - 1), x + 1),
    ],
)
def test_separable_after_a_change_of_the_function(equation, special):
    found = solved(equation)
    if special is not None:
        assert Eq(y, special) in found


@pytest.mark.parametrize(
    "equation",
    [
        (x**2 * y**2 + x) * p - x * y**2 + y,  # 22056
        x * (-x - 2 * y + 1) * p + (2 * x + y + 1) * y,  # 5171
    ],
)
def test_integrating_factors(equation):
    assert Eq(y, 0) in solved(equation)


@pytest.mark.parametrize(
    "equation, particular",
    [
        (p - y**2 - a * tan(b * x) ** m * (x * y + 1), -1 / x),  # 13373
        (p - y**2 - a * b + a * (a - b) * tan(b * x) ** 2, a * tan(b * x)),  # 13358
        (
            (a * sin(b * x) + m) * (p - y**2) - a * b**2 * sin(b * x),  # 13344
            -a * b * cos(b * x) / (a * sin(b * x) + m),
        ),
    ],
)
def test_riccati_with_a_particular_solution(equation, particular):
    assert Eq(y, particular) in solved(equation)


def test_initial_conditions():
    found = dsolve(x * p - y - x * sqrt(x**2 + y**2), y, ics={f(1): 0})  # 11426
    assert not found.has(C1)
    assert abs(complex(found.rhs.subs(x, 1).evalf())) < 1e-9
    assert is_solution(x * p - y - x * sqrt(x**2 + y**2), found)


@pytest.mark.parametrize(
    "equation, conditions, count",
    [
        # -sqrt(1 - x**2) has the sign of another equation.
        (y - x * p - sqrt(1 + p**2), {f(0): -1}, 0),
        (y - x * p - sqrt(1 + p**2), {f(0): 1}, 2),
        (y - x * p - sqrt(1 + p**2), {f(0): 2}, 2),
        (y - x * p - x * sqrt(1 + p**2), {f(1): -1}, 0),
        (y - x * p - x * sqrt(1 + p**2), {f(1): 1}, 1),
        (y - x * p - p**2, {f(0): 2}, 2),
        (sqrt(p) - y, {f(0): -1}, 0),
        # Each parabola solves it on one side of 0 only.
        (p - sqrt(y + x**2), {f(0): 0}, 0),
    ],
)
def test_initial_conditions_choose_the_branch(equation, conditions, count):
    try:
        found = dsolve(equation, y, ics=conditions)
    except (NotImplementedError, ValueError):
        found = []
    found = found if isinstance(found, list) else [found]
    assert len(found) == count
    [(at, value)] = conditions.items()
    for s in found:
        assert (s.rhs.subs(x, at.args[0]) - value).simplify() == 0
        left = equation.subs(y, s.rhs).doit().subs(x, at.args[0] + Rational(1, 50))
        assert abs(complex(left.evalf())) < 1e-9


@pytest.mark.parametrize(
    "equation, value, slopes",
    [
        (y - 2 * x * p - p**2, 1, {-1, 1}),
        (y - 2 * x * p - p**2, 4, {-2, 2}),
        (y + x * p - p**2, 1, {-1, 1}),
        (y - 2 * x * p + p**2, -1, {-1, 1}),
        (y - 3 * x * p - p**2, 1, {-1, 1}),
        (p**2 - y - x**2, 1, {-1, 1}),
        (p - sqrt(y + 4 * x**2), 1, {1}),
    ],
)
def test_series_where_no_constant_can_be_fitted(equation, value, slopes):
    found = dsolve(equation, y, ics={f(0): value})
    found = found if isinstance(found, list) else [found]
    parts = [s.rhs.removeO() for s in found]
    assert {s.diff(x).subs(x, 0) for s in parts} == slopes
    assert len(parts) == len(slopes)
    for part in parts:
        assert part.subs(x, 0) == value
        left = equation.subs(y, part).doit()
        small, smaller = (
            abs(left.subs(x, Rational(1, n)).evalf(30)) for n in (50, 100)
        )
        # The rest is of the order of x**5.
        assert smaller <= max(small / 2**4.5, 1e-25)


def test_no_half_of_a_solution():
    found = dsolve(p - sqrt(y + x**2), y)
    found = found if isinstance(found, list) else [found]
    assert found and all(s.has(C1) for s in found)


def test_unsolved_equations_are_still_refused():
    with pytest.raises(NotImplementedError):
        dsolve(p**5 - y * p + sin(x), y)


def test_no_infinite_solution():
    # sin(x/y) is zero for y = x/pi, and not for y = zoo*x (9143).
    found = dsolve(x * sin(x / y) * p / y**2 - sin(x / y) / y, y)
    found = found if isinstance(found, list) else [found]
    assert Eq(y, C1 * x) in found
    assert not any(s.rhs.has(zoo) for s in found)


def test_a_relation_that_fits_only_in_a_limit():
    # An integral with a Piecewise gave a false relation, which hardly differs from
    # the right one far away (4820).
    found = dsolve(x * p - x / cos(y / x) ** 2 - y, y)
    assert is_solution(x * p - x / cos(y / x) ** 2 - y, found)


def test_an_equation_with_cases():
    # f = 1 solves it for x >= 1 only, and not from the start (17193).
    slope = Piecewise((x, (0 <= x) & (x < 1)), (0, x >= 1))
    try:
        found = dsolve(p - slope, y, ics={f(0): 1})
    except (NotImplementedError, ValueError):
        return
    assert found.rhs.subs(x, Rational(1, 2)) == Rational(9, 8)


def test_special_solutions_meet_the_condition_for_the_slope():
    # The lines -1 + a*x and -1 - a*x solve the equation with another slope at 0.
    a = symbols("a")
    found = dsolve(p.diff(x) ** 2 + p**2 - a**2, y, ics={f(0): -1, p.subs(x, 0): 0})
    assert len(found) == 2
    for solution in found:
        assert solution.rhs.subs(x, 0) == -1
        assert solution.rhs.diff(x).subs(x, 0) == 0


def test_an_equation_for_the_tangent():
    # 20345: C1*exp(-x**2) - x**2/2 + 1/2 is -tan(y). The points are on the real line
    # and on both sides of the cuts of atan, which are above I and below -I.
    equation = p / cos(y) ** 2 + 2 * x * tan(y) - x**3
    solution = dsolve(equation, y)
    assert not solution.rhs.has(O, Integral)
    tangent = C1 * exp(-(x**2)) - x**2 / 2 + Rational(1, 2)
    sides = set()
    for c1 in (Rational(1, 2), -3, 2 * I, -2 * I, -3 + 3 * I, -3 - 3 * I):
        residual = equation.subs(y, solution.rhs.subs(C1, c1)).doit()
        for at in (Rational(-7, 5), Rational(1, 100), Rational(3, 5), Rational(11, 10)):
            assert abs(residual.subs(x, at).evalf()) < 1e-9
            w = complex(tangent.subs({C1: c1, x: at}))
            if abs(w.imag) > 1:
                sides.add((w.real > 0, w.imag > 0))
    assert len(sides) == 4


def test_the_series_of_a_factor_stays():
    # 20345: cos(y)**2 is below a fraction, and the series has its O(x**6).
    equation = p / cos(y) ** 2 + 2 * x * tan(y) - x**3
    found = dsolve(equation, y, hint="1st_power_series")
    assert found.has(O)
    with_c1 = found.rhs.removeO().subs(C1, Rational(1, 2))
    residual = equation.subs(y, with_c1).doit()
    assert abs(residual.subs(x, Rational(1, 100)).evalf()) < 1e-9
