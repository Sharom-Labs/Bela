"""Linear systems where some equations have no derivatives, or the matrix of
the derivatives is singular."""

from random import Random

import pytest
from sympy_bela.sympy import (
    Derivative,
    Eq,
    Function,
    Symbol,
    cos,
    dsolve,
    simplify,
    sin,
    sqrt,
    symbols,
)
from sympy_bela.sympy.solvers.ode.systems import dsolve_system

x = Symbol("x")
a = Symbol("a")
f, g, h = (Function(name)(x) for name in "fgh")
df, dg, dh = (u.diff(x) for u in (f, g, h))


def solve(equations, conditions=None):
    functions = [u for u in (f, g, h) if any(e.has(u) for e in equations)]
    return dsolve_system(
        [Eq(e, 0) for e in equations], funcs=functions, t=x, ics=conditions
    )


def constants(equations, conditions=None):
    """The number of constants of the only solution, which has to hold."""
    [solution] = solve(equations, conditions)
    values = {s.lhs: s.rhs for s in solution}
    for equation in equations:
        assert simplify(equation.subs(values).doit()) == 0, (equations, solution)
    free = set().union(*(s.rhs.free_symbols for s in solution))
    return sum(s.name.startswith("C") for s in free)


@pytest.mark.parametrize(
    "equations, count",
    [
        ([df - g, f - g], 1),
        ([df - g, g - x], 1),
        ([df - f, g - f - 1], 1),
        ([df - g, df - f], 1),
        ([df - g, f - x], 0),
        ([f.diff(x, 2) - g, g - f], 2),
        ([df - f - dg, f + g], 1),
        ([df + dg - f, df + dg - g], 1),
        ([2 * df + 2 * dg - g - x, df + dg - f], 1),
        ([df - f, g - f**2], 1),
        ([x * df - g, g - x * f - h, h - x**2], 1),
        ([df - g, dg - h, f - x**3], 0),
    ],
)
def test_equations_without_derivatives(equations, count):
    assert constants(equations) == count


def test_the_functions_are_found_without_naming_them():
    for equations in ([Eq(df, g), Eq(g, x)], [Eq(g, x), Eq(df, g)]):
        values = {s.lhs: s.rhs for s in dsolve(equations)}
        assert values[g] == x
        assert values[f].diff(x) == x and len(values[f].free_symbols) == 2
    # Here `g` can be a given function or an unknown one.
    with pytest.raises(ValueError):
        dsolve([Eq(df, f), Eq(df, 2 * f - g * h)])


def test_orders_far_apart():
    # The binomials of the 70th derivative of x*f don't fit in 64 bits.
    with pytest.raises(NotImplementedError):
        solve([f.diff(x, 70) - g, x * f - 1])


def test_contradictory_equations_have_no_solution():
    assert solve([df + dg - 1, df + dg - x]) == []


@pytest.mark.parametrize(
    "equations",
    [
        # Twice the same equation.
        [df + dg - f, 2 * df + 2 * dg - 2 * f],
        # Contradictory for some values of `a`.
        [df + dg - a, df + dg],
        [df * dg - f, df * dg - g],
    ],
)
def test_systems_without_one_solution_are_refused(equations):
    with pytest.raises(NotImplementedError):
        solve(equations)


@pytest.mark.parametrize(
    "one",
    [sin(x) ** 2 + cos(x) ** 2, sqrt(5 + 2 * sqrt(6)) - sqrt(2) - sqrt(3) + 1],
)
def test_a_zero_that_is_not_proved_decides_nothing(one):
    # Both are 1. The first system has many solutions, as any with f + g = x, and
    # the second one has f = g = C1*exp(x/2).
    with pytest.raises(NotImplementedError):
        solve([df + dg - one, df + dg - 1])
    try:
        found = solve([one * df + dg - f, df + dg - g])
    except NotImplementedError:
        return
    for solution in found:
        values = {s.lhs: s.rhs for s in solution}
        assert simplify(values[f] - values[g]) == 0
        assert simplify(values[f].diff(x) - values[f] / 2) == 0


def test_conditions_have_to_agree_with_the_equations():
    f0, g0 = f.subs(x, 0), g.subs(x, 0)
    assert constants([df - g, g - x], {f0: 1, g0: 0}) == 0
    with pytest.raises((ValueError, NotImplementedError)):
        solve([df - g, g - x], {f0: 1, g0: 5})
    with pytest.raises((ValueError, NotImplementedError)):
        solve([df - f, g - f - x], {f0: 1, g0: 5})
    assert constants([df - f, g - f - x], {f0: 1, g0: 1}) == 0
    assert constants([df - g, f - x], {f0: 0}) == 0
    with pytest.raises((ValueError, NotImplementedError)):
        solve([df - g, f - x], {f0: 1})


def test_as_many_constants_as_the_degree_of_the_determinant():
    random = Random(7)
    s = symbols("s")
    for _ in range(30):
        m = [random.randint(-1, 1) for _ in range(4)]
        n = [random.randint(-2, 2) for _ in range(4)]
        p, q = random.randint(-1, 1), random.randint(-1, 1)
        equations = [
            m[0] * df + m[1] * dg + n[0] * f + n[1] * g - p,
            m[2] * df + m[3] * dg + n[2] * f + n[3] * g - q * x,
        ]
        if not all(any(e.has(u) for e in equations) for u in (f, g)):
            continue
        if not any(e.has(Derivative) for e in equations):
            continue
        determinant = (
            (m[0] * s + n[0]) * (m[3] * s + n[3])
            - (m[1] * s + n[1]) * (m[2] * s + n[2])
        ).expand()
        if determinant == 0:
            try:
                assert solve(equations) == []
            except NotImplementedError:
                pass
        else:
            assert constants(equations) == determinant.as_poly(s).degree(), equations
