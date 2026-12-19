"""Pinned-master nonlinsolve correctness fixes, PRs #28714/#28773/#28985."""

import sympy_bela.sympy as S
import pytest


@pytest.mark.parametrize("constant", [1, 5, -1, S.Rational(1, 2), S.sqrt(2)])
@pytest.mark.parametrize("count", [1, 2])
def test_nonzero_constants_have_no_solutions(constant, count):
    x, y = S.symbols("x y")
    assert S.nonlinsolve([constant], [x, y][:count]) is S.EmptySet


@pytest.mark.parametrize("target", ["sin(x)", "x+y"])
def test_recast_target_does_not_drop_an_independent_constraint(target):
    x, y = S.symbols("x y")
    if target == "sin(x)":
        symbol, values = S.sin(x), (-S.sin(1), S.sin(1))
    else:
        symbol, values = x + y, (y - 1, y + 1)
    assert S.nonlinsolve([x**2 - 1], symbol) == S.FiniteSet(
        *((value,) for value in values)
    )


def test_cancelled_denominator_still_has_no_solution():
    x = S.Symbol("x")
    assert S.nonlinsolve([S.Eq(x + 1 / x, 1 / x)], [x]) is S.EmptySet


@pytest.mark.parametrize(
    "equations",
    ["[Abs(x)-y]", "[Abs(x)-1,x-y]", "[Abs(x)-1,y-2]", "[Abs(x)-2,x+y]"],
)
def test_abs_system_does_not_claim_only_real_branches(equations):
    x, y = S.symbols("x y")
    system = eval(equations, {"x": x, "y": y, "Abs": S.Abs})
    with pytest.raises(NotImplementedError) as error:
        S.nonlinsolve(system, x, y)
    assert (
        str(error.value)
        == "nonlinsolve cannot solve equations with Abs in the complex domain"
    )


@pytest.mark.parametrize("coupling", ["x*y-4", "x-y"])
def test_interval_cannot_be_substituted_as_a_scalar(coupling):
    x, y = S.symbols("x y")
    equation = eval(coupling, {"x": x, "y": y})
    with pytest.raises(NotImplementedError) as error:
        S.nonlinsolve([S.sign(x) - 1, equation], [x, y])
    assert str(error.value) == (
        "nonlinsolve cannot handle solution of type Interval for symbol x. "
        "Got Interval.open(0, oo) from equation sign(x) - 1."
    )


def test_single_unresolved_equation_keeps_masters_set_valued_component():
    x = S.Symbol("x")
    unresolved = S.ConditionSet(x, S.Eq(S.sign(x) - 1, 0), S.Complexes)
    assert S.nonlinsolve([S.sign(x) - 1], [x]) == S.FiniteSet((unresolved,))
