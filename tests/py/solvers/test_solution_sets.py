"""Solution sets against the equation itself: every point of a grid where the
equation is defined and holds is in the set, and no other point is."""

import itertools

import pytest

from sympy_bela.sympy import (
    Abs, ConditionSet, E, Eq, Expr, FiniteSet, Function, I, Interval, N, Rational, S, Symbol, acoth, asin, atanh, checksol, cos,
    cosh, cot, coth, csc, csch, dsolve, exp, expand, log, nan, nonlinsolve, oo, pi, preorder_traversal, sec, simplify, sin, sinh, solve,
    solveset, sqrt, symbols, tan, tanh, zoo,
)

x, y, z, w = symbols("x y z w")
THIRD, QUARTER = Rational(1, 3), Rational(1, 4)

REAL = (
    [Rational(k, 2) for k in range(-7, 8)]
    + [k * pi / 6 for k in range(-12, 13) if k]
    + [log(2), log(3), log(6), -log(2), pi**2 / 10**24]
)
COMPLEX = (
    REAL
    + [I * k / 2 for k in range(-4, 5) if k]
    + [I * pi * k / 2 for k in range(-8, 9) if k]
    + [1 + I, -1 + I, -1 - I, 1 - I, log(6) + 2 * I * pi, log(4) + 2 * I * pi, log(4) + 4 * I * pi]
)


def holds(f, point):
    """Whether `f` is defined and zero at the point."""
    for e in preorder_traversal(f):
        if isinstance(e, Expr) and e.has(x):
            value = e.subs(x, point)
            if value.has(zoo, oo, -oo, nan) or not abs(complex(N(value, 20))) < 1e40:
                return False
    value = expand(f.subs(x, point))
    return bool(value == 0 or abs(complex(N(value, 60, maxn=600))) < 1e-50)


EQUATIONS = [
    # Radicals.
    sqrt(x**2) - x,
    sqrt(x**2 + 2 * x + 1) - x - 1,
    sqrt(x * (x - 1)) - sqrt(x) * sqrt(x - 1),
    sqrt(exp(x)) + 1,
    sqrt(exp(x)) - 2,
    (x**3) ** THIRD - x,
    (x**4) ** QUARTER - x,
    sqrt(1 / x) - 1 / sqrt(x),
    sqrt(exp(2 * x)) - exp(x),
    sqrt(exp(x) + 3) + exp(x) - 3,
    sqrt(x + 3) - x + 3,
    sqrt(x) + pi / 10**12,
    sqrt(1 - cos(x) ** 2) + sin(x),
    sqrt(sin(x) ** 2) - sin(x),
    # Points where the equation is undefined.
    sin(x) * csc(x) - 1,
    tan(x) * cot(x) - 1,
    sin(x) * sin(2 * x) * csc(x),
    sin(2 * x) * csc(x),
    cos(x) * sin(x) * sec(x),
    tan(x) * cos(x),
    tan(x) - sin(x) * sec(x),
    tanh(x) * coth(x) - 1,
    sinh(x) * csch(x) - 1,
    sin(x) / tan(x) - cos(x),
    sin(x) / x,
    (x**2 - 1) / (x - 1),
    x * log(x),
    (x**2 - x) / sqrt(x),
    log(x**2) - 2 * log(x),
    (cos(x) ** 2 - 1) / sin(x),
    1 / (x - 1) - x / (x - 1) / x,
    sin(1 / x),
    cosh(x) - 1,
]


@pytest.mark.parametrize("domain,points", [(S.Reals, REAL), (S.Complexes, COMPLEX)], ids=["real", "complex"])
@pytest.mark.parametrize("f", EQUATIONS, ids=str)
def test_solveset_on_a_grid(f, domain, points):
    solutions = solveset(f, x, domain)
    for point in points:
        claimed = solutions.contains(point)
        if claimed not in (S.true, S.false):
            claimed = simplify(claimed)
        # An undecided membership claims nothing.
        if claimed in (S.true, S.false):
            assert (claimed == S.true) == holds(f, point), (solutions, point)


def test_known_solutions_are_definite():
    assert solveset(sqrt(exp(x)) + 1, x) == S.EmptySet
    assert solveset(sqrt(x) + pi / 10**12, x) == S.EmptySet
    assert solveset(sqrt(exp(x) + 3) + exp(x) - 3, x, S.Reals) == FiniteSet(0)
    assert solveset(sin(x) * csc(x) - 1, x, Interval(0, 2 * pi)).contains(pi) == S.false
    [root] = solveset(sqrt(x + 3) - x + 3, x)
    assert simplify(sqrt(root + 3) - root + 3) == 0
    # A set that isn't known to be complete says so.
    assert solveset(sqrt(x**2) - x, x).has(ConditionSet)


def test_sums_of_radicals_have_definite_roots():
    f = sqrt(x) + sqrt(x + 1) + sqrt(x + 2) - 5
    [root] = solveset(f, x)
    assert abs(N(f.subs(x, root), 30)) < 1e-25


def test_radical_roots_are_decided():
    f = sqrt(2) * x * sqrt(1 / (x + 1)) + (x + 1) * (sqrt(2) * sqrt(1 / (x + 1)) - 1)
    solutions = solveset(f, x)
    assert not solutions.has(ConditionSet)
    assert solutions.contains(-1) == S.false
    found = [N(v) for part in solutions.atoms(FiniteSet) for v in part if v != -1]
    assert sorted(round(complex(v).real, 6) for v in found) == [-0.287258, 5.879362]
    # The third root of the polynomial without radicals.
    assert abs(N(f.subs(x, -0.592104108445571))) > 0.8


SYSTEMS = [
    [x * y, x * z],
    [x * (y - z), x * (y + z)],
    [x * (y - 1), x * (z - 1)],
    [(x - 1) * (y - 2), (x - 1) * (z - 3)],
    [x**2 - y**2, x * z - y * z],
    [x**2 + y**2 - 1, x * z],
    [x * y * z, x + y],
    [x * y, y * z, x * z],
    [x * y - x, x * z - x**2],
    [x * z, x * w, y * z, y * w],
]


@pytest.mark.parametrize("system", SYSTEMS, ids=str)
def test_no_component_of_a_system_is_lost(system):
    variables = [x, y, z] + [w] * any(e.has(w) for e in system)
    families = solve(system, variables, dict=True)
    for family in families:
        assert all(simplify(e.subs(family)) == 0 for e in system)
    for point in itertools.product([-1, 0, 1, 2, 3], repeat=len(variables)):
        at = dict(zip(variables, point))
        if all(e.subs(at) == 0 for e in system):
            assert any(all(v.subs(at) == at[k] for k, v in family.items()) for family in families), (families, point)


@pytest.mark.parametrize(
    "f",
    [
        sqrt(x**2) - x,
        (x**3) ** THIRD - x,
        sqrt(x) * sqrt(x + 1) - sqrt(x * (x + 1)),
        sqrt(1 - cos(x) ** 2) + sin(x),
        sqrt(2 * x + 1) / sqrt(x) - sqrt(2 + 1 / x),
    ],
    ids=str,
)
def test_solve_does_not_hide_a_region_of_solutions(f):
    with pytest.raises(NotImplementedError):
        solve(f, x)


def test_solve_without_a_solution():
    p = Symbol("p", positive=True)
    assert solve(sqrt(x) + 1, x) == []
    assert solve(sqrt(x) + p, x) == []
    assert solve(sqrt(x) + pi / 10**12, x) == []


def test_a_small_residual_is_no_solution():
    tiny = S(1) / 10**12
    assert checksol(x**2 - 2, x, sqrt(2)) is True
    assert checksol(x**2 - 2, x, sqrt(2) + tiny) is False
    assert checksol(exp(x) - E, x, 1 + tiny) is False
    assert checksol(sqrt(x) - sqrt(2) - sqrt(3), x, 5 + 2 * sqrt(6)) is True
    assert checksol(sqrt(x) - sqrt(2) - sqrt(3), x, 5 + 2 * sqrt(6) + S(1) / 10**40) is False
    # Floats have a tolerance.
    assert checksol(x**2 - 2.0, x, 1.4142135623731) is True


@pytest.mark.parametrize("g", [(acoth, coth), (atanh, tanh)], ids=str)
def test_an_inverse_function_is_proved(g):
    assert checksol(g[0](x) - 25, x, g[1](25)) is True


@pytest.mark.parametrize("right", [x - 30, x, -x - 1000], ids=str)
def test_the_branch_of_an_ode_with_a_root(right):
    # sqrt(f') = right holds only where right is not negative.
    f = Function("f")
    solutions = dsolve(sqrt(f(x).diff(x)) - right)
    for solution in solutions if isinstance(solutions, list) else [solutions]:
        residual = sqrt(solution.rhs.diff(x)) - right
        on_branch = next(at for at in (-5000, 5000) if right.subs(x, at) > 0)
        assert abs(N(residual.subs(x, on_branch).doit())) < 1e-9
        # A held-out point can yield NaN, not a real residual to compare.
        off_branch = -on_branch
        with_value = residual.subs(x, off_branch).doit()
        assert with_value is S.NaN or with_value.is_zero is False


def test_nonlinsolve_keeps_all_components():
    solutions = nonlinsolve([x * y, x * z], [x, y, z])
    assert {tuple(s) for s in solutions} == {(0, y, z), (x, 0, 0)}
