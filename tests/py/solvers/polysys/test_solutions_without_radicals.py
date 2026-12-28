"""Polynomial systems whose solutions radicals can't express: every solution
is there, through CRootOf, or the solver says that it can't list them."""

import pytest
from sympy_bela.sympy import (
    ConditionSet,
    CRootOf,
    FiniteSet,
    I,
    N,
    S,
    nonlinsolve,
    solve,
    sqrt,
    symbols,
)
from sympy_bela.sympy.polys.polyerrors import UnsolvableFactorError
from sympy_bela.sympy.solvers.polysys import solve_poly_system

x, y, z, a = symbols("x y z a")

# The systems and their numbers of distinct solutions.
SYSTEMS = {
    "shape": ([x**2 + y**2 - 4, y - x**3 + 1], [x, y], 6),
    "beside radicals": ([x**3 + y**2 - 2, x**2 + y**3 - 2], [x, y], 9),
    "over a radical": ([x**2 - 2, y**5 - x * y - 1], [x, y], 10),
    "no unknown separates": ([x**6 - x - 1, y**2 - x**2], [x, y], 12),
    "multiple": ([(x**5 - x - 1) ** 2, y * (y - x), (y - 1) ** 2 * (y - x)], [x, y], 5),
    "number field": ([x**5 - x - sqrt(2), y - I * x], [x, y], 5),
    "three unknowns": ([x**2 + y - z, y**2 + z - 1, z**2 + x - 2], [x, y, z], 8),
    "one unknown": ([x**5 - x - 1], [x], 5),
}


def check(points, system, unknowns, count):
    points = [tuple(p) for p in points]
    values = [[complex(N(v, 20)) for v in p] for p in points]
    assert len(values) == count
    for i, p in enumerate(values):
        at = dict(zip(unknowns, p, strict=True))
        assert all(abs(complex(N(e.subs(at)))) < 1e-8 for e in system)
        for q in values[:i]:
            assert max(abs(s - t) for s, t in zip(p, q, strict=True)) > 1e-6


@pytest.mark.parametrize("name", SYSTEMS)
def test_every_solution_is_listed(name):
    system, unknowns, count = SYSTEMS[name]
    check(nonlinsolve(system, unknowns), system, unknowns, count)
    check(solve_poly_system(system, *unknowns), system, unknowns, count)
    found = solve(system, unknowns, dict=True)
    check([[s[v] for v in unknowns] for s in found], system, unknowns, count)


def test_strict_refuses_solutions_without_radicals():
    system = [(x - 1) * (x**5 - x + 1), y**2 - 1]
    with pytest.raises(UnsolvableFactorError):
        solve_poly_system(system, x, y, strict=True)


def test_inexact_coefficients():
    found = nonlinsolve([1.5 * x**5 - x - 1, y - x], [x, y])
    assert len(found) == 5


def test_parameters_are_never_dropped():
    system = [x**5 - a * x - 1, y - x]
    with pytest.raises(NotImplementedError):
        solve_poly_system(system, x, y)
    with pytest.raises(NotImplementedError):
        solve(system, [x, y])
    assert not isinstance(nonlinsolve(system, [x, y]), type(S.EmptySet))
    # A factor without the parameter has its roots all the same.
    r = CRootOf(x**5 - x - 1, 0)
    found = solve_poly_system([(x - a) * (x**5 - x - 1), y - a * x], x, y)
    assert len(found) == 6
    assert (a, a**2) in found
    assert (r, a * r) in found


def test_inconsistent_systems_are_empty():
    assert solve([x**5 - x - 1, x**5 - x - 2], [x]) == []
    assert nonlinsolve([x**5 - x - 1, y - x, x - y - 1], [x, y]) is S.EmptySet


def test_real_and_complex_passes_give_each_solution_once():
    # Three real roots, which the two passes write differently.
    found = nonlinsolve([y**3 - 3 * y**2 + 1, x - y], [x, y])
    assert len(found) == 3
    values = sorted(complex(p[0]).real for p in found)
    assert values == pytest.approx([-0.532089, 0.652704, 2.879385], abs=1e-5)


def test_points_close_to_each_other_are_different():
    near = 1 + S(10) ** -14
    found = nonlinsolve([(x - 1) * (x - near), y**3 - 3 * y + 1], [x, y])
    assert len(found) == 6
    assert {p[0] for p in found} == {1, near}
