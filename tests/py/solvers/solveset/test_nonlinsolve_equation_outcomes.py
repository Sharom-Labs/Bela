"""An equation of a system can have no solution, be unsolved, or hold already.

The system has no solution in the first case, keeps the equation as a
condition in the second, and only the last one adds nothing.
"""

from itertools import permutations

import pytest
import sympy_bela.sympy as s
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela.sympy.solvers.solveset import substitution

x, y = s.symbols("x y")

UNSOLVABLE = [
    s.asin(x) - 2,
    s.acosh(x) + 1,
    s.atan(x) - 2,
    s.exp(x),
    s.tan(x) - s.I,
    s.sqrt(x) + 1,
    s.cbrt(x) + 5,
]
SOLVABLE = [x - 1, x**2 - 4, s.exp(x) - 1, s.sin(x), s.cosh(x) - 1]


@given(st.sampled_from(UNSOLVABLE), st.sampled_from(SOLVABLE), st.data())
def test_equation_without_solution_empties_the_system(impossible, other, data):
    equations = data.draw(st.permutations([impossible, other.subs(x, y)]))
    unknowns = data.draw(st.permutations([x, y]))
    assert s.nonlinsolve(equations, unknowns) is s.EmptySet


@pytest.mark.parametrize("impossible", [s.asin(x) - 2, s.exp(x), s.atan(x) - 2])
def test_coupled_equation_does_not_hide_the_contradiction(impossible):
    for equations in permutations([impossible, x - y]):
        assert s.nonlinsolve(equations, [x, y]) is s.EmptySet


@pytest.mark.parametrize(
    "equations, inside, outside",
    [
        # The values of x that solve the second equation are not found.
        ([y - 1, x + s.sin(x)], [(0, 1)], [(1, 1), (0, 0)]),
        ([y**2 - 1, x + s.sin(x)], [(0, 1), (0, -1)], [(1, 1), (0, 0)]),
        ([x - y, s.asin(y) - x], [(0, 0)], [(2, 2)]),
    ],
)
def test_unsolved_equation_stays_a_condition(equations, inside, outside):
    result = s.nonlinsolve(equations, [x, y])
    for point in inside:
        assert result.contains(point) is s.true
    for point in outside:
        assert result.contains(point) is s.false


def test_periodic_values_are_checked_for_every_integer():
    # x = 2*n*pi solves the first equation, cos(x/2) = 1 only for even n.
    result = s.nonlinsolve([s.sin(x), s.cos(x / 2) - 1, y], [x, y])
    ((values, _),) = result
    for k in range(-3, 4):
        assert values.contains(4 * k * s.pi) is s.true
        assert values.contains((4 * k + 2) * s.pi) is s.false
    # Only two of the zeros of sin are roots of the second equation.
    result = s.nonlinsolve([s.sin(x), x**2 - 4 * s.pi**2, y], [x, y])
    assert result == s.FiniteSet((-2 * s.pi, 0), (2 * s.pi, 0))


@pytest.mark.parametrize(
    "equations",
    [
        [s.cosh(x) - 1, s.exp(y) - 1],
        [s.sin(x), x + y],
        [s.exp(x) - s.sin(y), s.exp(-y) - 3],
        [s.sin(x), s.sin(y), x - y],
        [s.cos(x) - y, s.sin(x) - y],
    ],
)
def test_no_internal_symbol_in_the_answer(equations):
    assert s.nonlinsolve(equations, [x, y]).free_symbols <= {x, y}


def test_isolated_solution_beside_a_family_is_kept():
    result = s.nonlinsolve([x * (x - s.log(y)), x * (y - 2)], [x, y])
    assert result == s.FiniteSet((0, y), (s.log(2), 2))


def test_substitution_reports_contradictions():
    assert substitution([y - 1, y - 2, x - 1], [x, y]) is s.EmptySet
    assert substitution([x + y, s.S.One], [x, y]) is s.EmptySet


def members(value):
    """Some members of a component: itself, or an ImageSet at a few integers."""
    if isinstance(value, s.ImageSet):
        if (
            not isinstance(value.lamda.variables, tuple)
            or len(value.lamda.variables) > 1
        ):
            return []
        return [value.lamda(k) for k in (-2, 0, 1, 3)]
    return [value]


FIRST = [s.sin(x), s.exp(x), x**2, x * (x - 1), s.cosh(x), s.sin(x) ** 2, s.log(x)]
SECOND = [x + y, x * y, y**2 + x, y - s.cos(x), y - s.exp(x), (x - 1) * (y - 2)]


@given(
    st.sampled_from(FIRST),
    st.sampled_from(SECOND),
    st.sampled_from([s.S(1), s.S(2), s.pi, s.pi / 2, -s.S(1)]),
    st.sampled_from([s.S(0), s.S(1), -s.S(2)]),
    st.booleans(),
)
def test_planted_solution_is_found_and_members_solve_the_system(f, g, x0, y0, swap):
    system = [f - f.subs(x, x0), g - g.subs({x: x0, y: y0})]
    result = s.nonlinsolve(system[::-1] if swap else system, [x, y])
    if not isinstance(result, s.FiniteSet):
        assert result.contains((x0, y0)) is not s.false
        return
    found = False
    for a, b in result:
        in_a, in_b = (
            v.contains(p) if isinstance(v, s.Set) else s.Eq(v, p)
            for v, p in ((a, x0), (b, y0))
        )
        found |= in_a is not s.false and in_b is not s.false
        if isinstance(a, s.ImageSet) and isinstance(b, s.ImageSet):
            continue
        for p in members(a):
            for q in members(b):
                # A free unknown takes any value.
                point = {x: p, y: q}
                point = {
                    k: v.subs({x: s.Rational(3, 7), y: s.Rational(3, 7)})
                    for k, v in point.items()
                }
                for equation in system:
                    assert abs(s.N(equation.subs(point))) < 1e-9
    assert found


def test_rational_affine_family_keeps_complex_free_parameters():
    # Elimination can use the first variable of the coupled row without
    # requiring either free variable (or the pivot) to be real.
    z, w = s.symbols("z w")
    equations = [2 * x - y + 3 * z - 2, w - 2]
    family = s.nonlinsolve(equations, (x, y, z, w))
    assert family == s.FiniteSet((1 + y / 2 - 3 * z / 2, y, z, 2))
    ((pivot, _, _, fixed),) = family
    point = {y: 5 + s.I, z: 7 - 2 * s.I}
    assert 2 * pivot.subs(point) - point[y] + 3 * point[z] == 2
    assert fixed == 2


def test_symbolic_cubic_system_back_substitution_keeps_all_three_branches():
    """All three generic branches solve the full mass-action system (q64390485)."""

    a, b, i, ai, bi, a0, b0, i0, k1, k2, k3, k4 = s.symbols(
        "A B I AI BI A_0 B_0 I_0 k1 k2 k3 k4", real=True
    )
    equations = [
        a0 - ai - a,
        b0 - bi - b,
        i0 - ai - bi - i,
        k1 * (a0 - ai) * i - k2 * ai,
        k3 * (b0 - bi) * i - k4 * bi,
    ]
    unknowns = (ai, bi, a, b, i)
    answer = s.nonlinsolve(equations, unknowns)
    assert len(answer) == 3
    point = dict(zip((a0, b0, i0, k1, k2, k3, k4), (7, 2, 5, 1, 2, 4, 3), strict=True))
    roots = []
    for solution in answer:
        values = [complex(v.xreplace(point).evalf(25)) for v in solution]
        assignment = dict(zip(unknowns, values, strict=True))
        for equation in equations:
            assert (
                abs(complex(equation.xreplace(point).subs(assignment).evalf(20))) < 1e-9
            )
        assert all(abs(values[-1] - root) > 1e-4 for root in roots)
        roots.append(values[-1])
