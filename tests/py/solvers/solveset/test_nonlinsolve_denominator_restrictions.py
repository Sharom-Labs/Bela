"""SymPy master PR #30540: restrictions belong to completed branches."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.solvers.solveset import substitution


@pytest.mark.parametrize("root,fixed", [(1, 1), (2, 3)])
def test_cancelled_denominator_is_still_excluded(root, fixed):
    x, y = S.symbols("x y", real=True)
    equation = (x**2 - root**2) / (x - root) - x - root
    expected = S.FiniteSet((S.Complement(S.FiniteSet(x), S.FiniteSet(root)), fixed))
    assert S.nonlinsolve([equation, y - fixed], [x, y]) == expected


@pytest.mark.parametrize("real", [False, True])
@pytest.mark.parametrize("denominator", ["x+y", "x*y-1"])
def test_coupled_restrictions_are_conditions_on_points(real, denominator):
    x, y, z = S.symbols("x y z", real=real) if real else S.symbols("x y z")
    d = eval(denominator, {"x": x, "y": y})
    domain = S.Reals if real else S.Complexes
    expected = S.ConditionSet(S.Tuple(x, y, z), S.Eq(z, 0) & S.Ne(d, 0), domain**3)
    result = S.nonlinsolve([z / d], [x, y, z])
    assert result == expected
    assert result.contains((1, 2, 0)) is S.true
    assert result.contains((1, 2, 1)) is S.false
    excluded = (1, -1, 0) if denominator == "x+y" else (1, 1, 0)
    assert result.contains(excluded) is S.false


@pytest.mark.parametrize(
    "expression,forbidden",
    [("(x-y)/(x*x+1)", [-S.I, S.I]), ("(x-y)/((x-2)*(y-3))", [2, 3])],
)
def test_single_free_parameter_gets_its_own_complement(expression, forbidden):
    x, y = S.symbols("x y")
    equation = eval(expression, {"x": x, "y": y})
    expected = S.FiniteSet((y, S.Complement(S.FiniteSet(y), S.FiniteSet(*forbidden))))
    assert S.nonlinsolve([equation], [x, y]) == expected


def test_invalid_polynomial_branch_is_removed_after_solving():
    x, y = S.symbols("x y")
    assert S.nonlinsolve([(x * y - x) / (x - 1) - y, y - 1], [x, y]) is S.EmptySet
    assert S.nonlinsolve([(x - y) / (x - 1), y - 2], [x, y]) == S.FiniteSet((2, 2))


def test_periodic_branch_is_not_deleted_at_its_zero_representative():
    x, y = S.symbols("x y")
    result = S.nonlinsolve([(S.exp(x) - 1) / x, y], [x, y])
    for point, membership in [
        ((2 * S.I * S.pi, 0), True),
        ((-2 * S.I * S.pi, 0), True),
        ((0, 0), False),
        ((1, 0), False),
        ((2 * S.I * S.pi, 1), False),
    ]:
        assert result.contains(point) is (S.true if membership else S.false)


def test_mixed_concrete_and_symbolic_branches_are_sets_of_points():
    x, y, z = S.symbols("x y z")
    result = substitution(
        [S.S.Zero],
        [x, y, z],
        result=[{x: S.S.One, y: S.S.One, z: S.S.One}, {x: x, y: S.S.Zero, z: z}],
        exclude=[x + z],
    )
    expected = S.Union(
        S.FiniteSet((1, 1, 1)),
        S.ConditionSet(S.Tuple(x, y, z), S.Eq(y, 0) & S.Ne(x + z, 0), S.Complexes**3),
    )
    assert result == expected
    assert result.contains((1, 1, 1)) is S.true
    assert result.contains((1, 0, 2)) is S.true
    assert result.contains((1, 0, -1)) is S.false


def test_function_target_recasting_preserves_bound_conditions():
    x, y, z = S.symbols("x y z")
    f = S.Function("f")
    result = S.nonlinsolve([z / (f(x) + y)], [f(x), y, z])
    assert isinstance(result, S.ConditionSet)
    assert result.free_symbols == set()
    assert result.contains((1, 1, 0)) is S.true
    assert result.contains((1, -1, 0)) is S.false


def test_complements_are_local_to_each_factor_branch():
    x, y = S.symbols("x y")
    result = S.nonlinsolve([(x - y) * (x - 2 * y) / (x - 1)], [x, y])
    expected = S.FiniteSet(
        (y, S.Complement(S.FiniteSet(y), S.FiniteSet(1))),
        (2 * y, S.Complement(S.FiniteSet(y), S.FiniteSet(S.Rational(1, 2)))),
    )
    assert result == expected


def test_unknown_function_restrictions_survive_fallback():
    x, y = S.symbols("x y")
    f = S.Function("f")
    assert S.nonlinsolve([(x - y) / f(x)], [x, y]) == S.ConditionSet(
        S.Tuple(x, y), S.Eq(x, y) & S.Ne(f(y), 0), S.Complexes**2
    )
    assert S.nonlinsolve([f(x) / (x + y)], [x, y]) == S.ConditionSet(
        S.Tuple(x, y), S.Eq(f(x), 0) & S.Ne(x + y, 0), S.Complexes**2
    )


def test_near_zero_denominator_does_not_delete_a_valid_float_branch():
    x, y = S.symbols("x y")
    a = S.Rational(999999999999, 10**12)
    result = S.nonlinsolve(
        [(x - a) * (y - 1) / (x - 1), x - a, y - S.Float("1.0")], [x, y]
    )
    assert isinstance(result, S.FiniteSet)
    assert len(result) == 1
    point = next(iter(result))
    assert abs(float(point[0]) - float(a)) < 1e-15
    assert float(point[1]) == 1.0


def test_periodic_set_assignments_remain_membership_conditions():
    x, y, z = S.symbols("x y z")
    f = S.Function("f")
    result = S.nonlinsolve([z / (f(x) + y), S.exp(f(x)) - 1], [f(x), y, z])
    assert isinstance(result, S.ConditionSet)
    assert result.free_symbols == set()
    for point, membership in [
        ((0, 1, 0), True),
        ((2 * S.I * S.pi, 1, 0), True),
        ((0, 0, 0), False),
        ((1, 1, 0), False),
        ((0, 1, 1), False),
    ]:
        assert result.contains(point) is (S.true if membership else S.false)
