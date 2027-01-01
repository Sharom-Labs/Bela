"""Systems of differential equations whose answers were wrong, incomplete, or
missing. Every solution is put into the equations, and compared with values."""

from cmath import isnan
from itertools import pairwise

import pytest
from sympy_bela.sympy import (
    Eq,
    Function,
    Matrix,
    Rational,
    Symbol,
    dsolve,
    exp,
    log,
    sin,
    sqrt,
)

x = Symbol("x")
f, g, h = (Function(name)(x) for name in "fgh")
df, dg, dh = (u.diff(x) for u in (f, g, h))
CONSTANTS = {"C1": Rational(7, 5), "C2": Rational(3, 7), "C3": Rational(5, 4)}
POINTS = [Rational(3, 10), Rational(7, 5), Rational(-4, 5)]


def solutions(answer, functions):
    """The solutions, each as a dictionary; an answer can be a list of solutions
    or the equations of all, one after the other."""
    answer = list(answer)
    if isinstance(answer[0], (list, set, tuple)):
        parts = answer
    else:
        n = len(functions)
        parts = [answer[i : i + n] for i in range(0, len(answer), n)]
    found = [{s.lhs: s.rhs for s in part} for part in parts]
    assert all(set(one) == set(functions) for one in found)
    return found


def assert_holds(equations, one):
    values = {s: CONSTANTS[s.name] for r in one.values() for s in r.free_symbols - {x}}
    compared = 0
    for equation in equations:
        left = (equation.lhs - equation.rhs).subs(one).doit().subs(values)
        for point in POINTS:
            size = complex(left.subs(x, point).evalf())
            if not isnan(size):
                assert abs(size) < 1e-9, (equation, one)
                compared += 1
    assert compared > len(equations)


@pytest.mark.parametrize(
    "equations",
    [
        [Eq(df, x * f * g), Eq(dg, x * g**2)],
        [Eq(df, x * f**2 * g), Eq(dg, x * f * g**2)],
        [Eq(df, x * g), Eq(dg, x / f)],
        [Eq(df, x * f * g**2), Eq(dg, x * f**2 * g)],
        [Eq(df, f**2 + g**2), Eq(dg, 2 * f * g)],
        [Eq(df, f**2 - g**2), Eq(dg, 2 * f * g)],
    ],
)
def test_the_functions_of_a_solution_belong_together(equations):
    try:
        found = solutions(dsolve(equations), [f, g])
    except NotImplementedError:
        return
    for one in found:
        assert_holds(equations, one)


def independent_constants(one):
    """How many constants change the values of the functions at a point: the rank
    of their derivatives with respect to the constants."""
    constants = sorted({s for r in one.values() for s in r.free_symbols - {x}}, key=str)
    values = {s: CONSTANTS[s.name] for s in constants} | {x: POINTS[0]}
    rows = [[r.diff(s).subs(values) for s in constants] for r in one.values()]
    return Matrix(rows).evalf(30).rank(iszerofunc=lambda e: abs(e) < 1e-12)


@pytest.mark.parametrize(
    "equations",
    [
        [Eq(df, f * g * sin(x)), Eq(dg, g**2 * sin(x))],
        [Eq(df, x * f**2), Eq(dg, x * g**2)],
        [Eq(df, x * f * g**2), Eq(dg, x * g**3)],
        [Eq(df, x * (f + 1) * g), Eq(dg, x * g**2)],
        [Eq(df, x * exp(f) * g), Eq(dg, x * g**2)],
        [Eq(df, x * f**2 * g), Eq(dg, x * f * g**2)],
        [Eq(df, f * g), Eq(dg, -f * g)],
        [Eq(df, f**2 + g**2), Eq(dg, 2 * f * g)],
    ],
)
def test_nonlinear_systems_have_a_constant_for_each_order(equations):
    found = solutions(dsolve(equations), [f, g])
    for one in found:
        assert_holds(equations, one)
    # Singular solutions, beside the general one, have fewer.
    assert max(map(independent_constants, found)) == 2


@pytest.mark.parametrize(
    "equations, start",
    [
        ([Eq(df, f * g), Eq(dg, -f * g)], (1, 1)),
        ([Eq(df, f * g), Eq(dg, -(g**2))], (1, 0)),
        ([Eq(df, f**2), Eq(dg, g**2)], (0, 1)),
        ([Eq(df, x * f**2), Eq(dg, x * g**2)], (1, 2)),
        ([Eq(df, f * g * sin(x)), Eq(dg, g**2 * sin(x))], (3, 2)),
        ([Eq(df, 1 / g), Eq(dg, 1 / f)], (1, 2)),
        ([Eq(df, 1 / g), Eq(dg, 1 / f)], (1, -2)),
    ],
)
def test_nonlinear_systems_with_initial_conditions(equations, start):
    conditions = {u.subs(x, 0): v for u, v in zip((f, g), start)}
    [one] = solutions(dsolve(equations, ics=conditions), [f, g])
    assert_holds(equations, one)
    for u, v in zip((f, g), start):
        assert (one[u].subs(x, 0) - v).simplify() == 0


def test_linear_systems_with_the_roots_of_a_cubic():
    equations = [Eq(df, g), Eq(dg, h), Eq(dh, f + g + h)]
    [one] = solutions(dsolve(equations), [f, g, h])
    assert_holds(equations, one)


def test_solutions_without_jumps():
    equation = Eq(f * f.diff(x, 2) - df**2, 1)
    solution = dsolve(equation, f, ics={f.subs(x, 0): -1, df.subs(x, 0): 1})
    # Past the zero of the slope the solution is still smooth.
    values = [complex(solution.rhs.subs(x, Rational(n, 10)).evalf()) for n in range(12)]
    steps = [abs(b - a) for a, b in pairwise(values)]
    assert max(steps) < 0.3
    for one in as_list(dsolve(f * f.diff(x, 2) - df**2 + f**2 * log(f), f)):
        if one.lhs == f:
            at = one.rhs.subs({Symbol("C1"): 1, Symbol("C2"): 0})
            values = [
                abs(complex(at.subs(x, Rational(n, 7)).evalf())) for n in range(-15, 16)
            ]
            assert max(abs(b - a) for a, b in pairwise(values)) < 0.6


def test_a_branch_for_some_constants_leaves_the_relation():
    equation = Eq(f.diff(x, 2), 1 / sqrt(f))
    for one in as_list(dsolve(equation, f)):
        assert one.lhs != f


def as_list(answer):
    return answer if isinstance(answer, list) else [answer]
