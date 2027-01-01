"""No solution of a system may leave out an equation."""

import pytest
from sympy_bela.sympy import (
    E,
    Eq,
    Function,
    Integral,
    Matrix,
    Rational,
    Symbol,
    cos,
    exp,
    log,
    pi,
    simplify,
    sin,
    solve,
    sqrt,
    symbols,
)

x, y, z, a, b = symbols("x y z a b")
p = Symbol("p", positive=True)
f = Function("f")
HARD = (x**2) ** y + x - 5


@pytest.mark.parametrize("options", [{}, {"dict": True}, {"manual": True}])
@pytest.mark.parametrize("unknowns", [x, [x], [x, z]])
@pytest.mark.parametrize(
    "system",
    [
        [a * x - 1, HARD],
        [HARD, a * x - 1],
        {a * x - 1, HARD},
        (a * x - 1, HARD),
        Matrix([a * x - 1, HARD]),
        [x**2 - a, sqrt(x) - b],
        [x - a, sin(x) - b],
        [x - a, exp(x) + x - b],
        [x - a, x**x - b],
        [(x - 1) * (x - 2), HARD],
        # An equation that has no unknown.
        [x - 1, b - 1],
        [x - 1, a - b],
        [x - 1, sin(b)],
    ],
)
def test_no_solution_for_general_parameters(system, unknowns, options):
    # As [x - a, x - b] has none.
    assert solve([x - a, x - b], x) == []
    assert solve(system, unknowns, **options) == []


def test_no_solution_as_a_set():
    assert solve([a * x - 1, HARD], x, set=True) == ([x], set())
    assert solve([a * x - 1, HARD, z - x], [x, z], set=True) == ([x, z], set())
    assert solve([x - 1, a - b], x, set=True) == ([x], set())


@pytest.mark.parametrize(
    "system, unknowns",
    [
        ([x - a, f(x) - 1], [x]),
        ([x - a, f(x) - 1, y - b], [x, y]),
        ([x - a, f(x).diff(x) - 1], [x]),
        ([x - 1, Integral(exp(-x * y**2) / (y**4 + 1), (y, 0, 1)) - 2], [x]),
        ([HARD, z * (x - 1 / a)], [x, z]),
        ([f(x).diff(x) - 1], [x]),
        (f(x).diff(x) - 1, [x]),
    ],
)
def test_undecided_equations_are_not_supported(system, unknowns):
    with pytest.raises(NotImplementedError):
        solve(system, unknowns)


def test_what_other_equations_exclude_stays_out():
    for check in (True, False):
        assert solve([x + y - 1, x + y - 2, sin(x) - y], [x, y], check=check) == []
    assert solve([x**2 + y - 1, x**2 + y - 2, sin(x) - y], [x, y]) == []


def test_solutions_that_hold_stay():
    assert solve([(x - 1) * (x - 2), sin(pi * x)], x) == [(1,), (2,)]
    assert solve([(x - 1) * (x - 2), exp(x) + x - 1 - E], x) == [(1,)]
    assert solve([(x - 1) * (x - a), exp(x) + x - 1 - E], x) == [(1,)]
    assert solve([x - a, sin(x) ** 2 + cos(x) ** 2 - 1], x) == {x: a}
    assert solve([x - 1, sin(b) ** 2 + cos(b) ** 2 - 1], x) == {x: 1}
    assert solve([x - p, log(x**2) - 2 * log(x)], x) == [(p,)]
    # For some values of a parameter, as with one equation.
    assert solve([x - a, sqrt(x**2) - x], x) == [(a,)]
    assert solve([x - a, y - b, x * y - a * b], [x, y]) == [(a, b)]


@pytest.mark.parametrize(
    "zero",
    [
        log(6) - log(2) - log(3),
        sin(1) ** 2 + cos(1) ** 2 - 1,
        sqrt(2) + sqrt(3) - sqrt(5 + 2 * sqrt(6)),
    ],
)
def test_a_factor_that_is_zero_in_another_form(zero):
    assert solve(zero * (x - 1), x) == solve(0, x) == []
    assert solve([zero * (x - 1), y - 1], [x, y]) == {y: 1}
    assert solve([zero * x - 1, y - 1], [x, y]) == []
    assert solve(zero * x**2 + x - 1, x) == [1]


def test_the_rest_of_sympys_test_with_an_equation_without_unknowns():
    # test_issue_5132 stops at the systems for x and z, which are without solution.
    square = [exp(x) ** 2 - sin(y) + z**2, 1 / exp(y) - 3]
    assert solve(square, x, z) == []
    value = -exp(2 * x) - sin(log(3))
    assert set(solve(square, y, z)) == {(-log(3), sqrt(value)), (-log(3), -sqrt(value))}
    plain = [exp(x) ** 2 - sin(y) + z, 1 / exp(y) - 3]
    assert solve(plain, x, z) == []
    assert solve(plain, set=True) == ([y, z], {(-log(3), value)})
    assert solve(plain, z, y) == [(value, -log(3))]
    assert set(solve(plain, x, y)) == {
        (log(-sqrt(-z - sin(log(3)))), -log(3)),
        (log(-z - sin(log(3))) / 2, -log(3)),
    }
    circle = (sqrt(x**2 + y**2) - sqrt(10), x + y - 4)
    assert solve(circle, set=True) == ([x, y], {(1, 3), (3, 1)})
    assert set(solve(circle, x, y)) == {(1, 3), (3, 1)}


def test_an_unknown_without_a_value_is_a_parameter():
    # log(1/b) + log(b) is 0 except for some b, as where a alone is the unknown.
    equation = log(a) + log(b)
    assert solve([equation], a) == [(1 / b,)]
    assert solve([equation], [a, b]) == [(1 / b, b)]
    assert solve([equation**2], dict=True) == [{a: 1 / b}]


@pytest.mark.parametrize("assumed", [False, True])
def test_singleton_system_keeps_the_scalar_radical_root(assumed):
    t = Symbol("x", **({"real": True} if assumed else {}))
    v = Symbol("y", **({"positive": True} if assumed else {}))
    equation = Eq(v, sqrt(t + 1) - sqrt(t))
    result = solve([equation], [t], dict=True)
    assert len(result) == 1
    root = result[0][t]
    assert simplify(root - (1 - v**2) ** 2 / (4 * v**2)) == 0
    # The principal real branch exists for 0 < y <= 1.
    for y0 in (Rational(1, 2), Rational(3, 4), 1):
        assert equation.subs({v: y0, t: root.subs(v, y0)})
    assert solve([equation.subs(v, 2)], [t], dict=True) == []


@pytest.mark.parametrize(
    ("equation", "roots"),
    [
        (2 * x - 1, [Rational(1, 2)]),
        (x**2 - 1, [-1, 1]),
        (exp(x) - 2, [log(2)]),
        (sin(x), [0, pi]),
        (x / (x - 1), [0]),
    ],
)
def test_singleton_system_roots_agree_with_the_scalar_equation(equation, roots):
    assert solve([equation], [x], dict=True) == [{x: root} for root in roots]
