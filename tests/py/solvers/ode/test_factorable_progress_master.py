"""Keep #27686's Float termination without its nonlinear false negatives."""

from pathlib import Path

import pristine_python
import pytest
import sympy_bela.sympy as S
from pristine_python import run_bela
from sympy_bela.sympy.integrals.risch import NonElementaryIntegral


@pytest.mark.parametrize(
    "coefficient,quadratic",
    [
        (S.Float("4000"), S.Float("0.000125")),
        (S.Float("4000", 30), S.Float("0.000125")),
        (S.Float("2.5"), S.Float("0.2")),
        (S.Float("-8.0"), S.Float("-0.0625")),
    ],
)
def test_float_second_derivative_does_not_recurse(coefficient, quadratic):
    x = S.Symbol("x")
    u = S.Function("u")(x)
    C1, C2 = S.symbols("C1 C2")
    equation = S.Eq(coefficient * S.diff(u, x, 2), 1)
    assert "factorable" not in S.classify_ode(equation, u)
    # Master's solve path deliberately returns default-precision Floats,
    # including for a 30-digit input; pin the exact form, not just its value.
    solution = S.dsolve(equation, u)
    assert solution == S.Eq(u, C1 + C2 * x + quadratic * x**2)
    # The master-compatible default-precision solution to the 30-digit
    # input has the same tiny, nonzero Float residual as master. Pin it
    # exactly rather than silently treating a rounded solution as exact.
    residual = coefficient * 2 * quadratic - 1
    expected_check = (True, 0) if residual.is_zero else (False, residual)
    assert S.checkodesol(equation, solution, u) == expected_check


def test_original_float_crashes_have_a_hard_deadline():
    _bounded("_assert_float_crashes")


def _assert_float_crashes():
    from sympy_bela.sympy.solvers.ode.single import Factorable, SingleODEProblem

    x = S.Symbol("x")
    u = S.Function("u")(x)
    C1, C2 = S.symbols("C1 C2")
    equations = [
        S.Eq(S.diff(u, x, 2) * 4000.0, 1),
        S.Eq(S.diff(u, x, 2) * S.Float(4000), S.Float(1)),
    ]
    for equation in equations:
        solution = S.dsolve(equation, u)
        assert solution == S.Eq(u, C1 + C2 * x + 0.000125 * x**2)
        assert S.checkodesol(equation, solution, u) == (True, 0)
    # Affine coefficient normalization is not progress, even when direct
    # integration would be safe. Keep master's existing hint selection.
    for coefficient in (S.Integer(2), S.Float(4000)):
        equation = coefficient * S.diff(u, x) - 1
        assert Factorable(SingleODEProblem(equation, u, x)).matches() is False
        solution = S.dsolve(equation, u)
        assert solution == S.Eq(u, C1 + x / coefficient)
        assert S.checkodesol(equation, solution, u) == (True, 0)
    # Solving for df would merely rescale these affine equations. They must
    # not enter recursive factorable dispatch, at either derivative order.
    for order in (1, 2):
        derivative = S.diff(u, x, order)
        for equation in (4.0 * derivative - u, derivative - 0.25 * u):
            assert Factorable(SingleODEProblem(equation, u, x)).matches() is False
            solution = S.dsolve(equation, u)
            assert S.checkodesol(equation, solution, u) == (True, 0)


@pytest.mark.parametrize(
    "example", ["fact_12", "fact_13", "fact_14", "fact_16", "fact_17", "fact_18"]
)
def test_original_factorable_solutions_are_preserved_with_deadline(example):
    _bounded("_assert_original_example", example)


def _bounded(function, *args):
    # A native recursion/hang must fail rather than wedge the pytest worker.
    result = run_bela(
        "import runpy, sys; sys.path.append(sys.argv[1]); "
        "ns = runpy.run_path(sys.argv[2]); ns[sys.argv[3]](*sys.argv[4:])",
        [
            str(Path(pristine_python.__file__).parent),
            str(Path(__file__).resolve()),
            function,
            *args,
        ],
    )
    assert result.returncode == 0, result.stderr


def test_nonlinear_progress_preserves_scaling_branches_and_order():
    _bounded("_assert_structural_reductions")


def _assert_structural_reductions():
    from sympy_bela.sympy.solvers.ode.single import Factorable, SingleODEProblem

    x = S.Symbol("x")
    u = S.Function("u")(x)
    du = S.diff(u, x)
    y = S.Dummy("y")
    C1 = S.Symbol("C1")
    expected = S.Eq(NonElementaryIntegral(1 / S.log(y**2), (y, u)), C1 + x)
    for scale in (1, -3, S.Float("2.5")):
        equation = scale * (S.exp(du) - u**2)
        solution = S.dsolve(equation, u)
        assert solution.dummy_eq(expected)
        assert S.checkodesol(equation, solution, u) == (True, 0)

    equation = S.sin(du) - x
    solutions = S.dsolve(equation, u, hint="factorable")
    assert isinstance(solutions, list) and len(solutions) == 2
    assert S.simplify(solutions[0].rhs.diff(x) - (S.pi - S.asin(x))) == 0
    assert S.simplify(solutions[1].rhs.diff(x) - S.asin(x)) == 0
    assert S.checkodesol(equation, solutions, u) == [(True, 0), (True, 0)]

    equation = S.diff(u, x, 2) + du**2 - u
    assert Factorable(SingleODEProblem(equation, u, x)).matches() is False


def _assert_original_example(example):
    from sympy_bela.sympy.core.cache import clear_cache
    from sympy_bela.sympy.solvers.ode.single import Factorable, SingleODEProblem

    x = S.Symbol("x")
    f = S.Function("f")
    u = f(x)
    du = S.diff(u, x)
    a0, a1, a2, a3, a4 = S.symbols("a0:5")
    equations = {
        "fact_12": S.exp(du) - u**2,
        "fact_13": du**2 - u**3,
        "fact_14": du**2 - u,
        "fact_16": du**2 - u**3,
        "fact_17": du - (a0 + a1 * x + a2 * x**2 + a3 * x**3 + a4 * x**4) ** (-0.5),
        "fact_18": S.sin(du) - f(2 * x),
    }
    C1 = S.Symbol("C1")
    y = S.Dummy("y")
    expected = {
        "fact_12": S.Eq(NonElementaryIntegral(1 / S.log(y**2), (y, u)), C1 + x),
        "fact_13": S.Eq(u, 4 / (C1**2 - 2 * C1 * x + x**2)),
        "fact_14": S.Eq(u, C1**2 / 4 - C1 * x / 2 + x**2 / 4),
        "fact_16": S.Eq(u, 4 / (C1**2 - 2 * C1 * x + x**2)),
        "fact_17": S.Eq(
            u,
            C1
            + S.Integral(
                1 / S.sqrt(a0 + a1 * x + a2 * x**2 + a3 * x**3 + a4 * x**4), x
            ),
        ),
        "fact_18": [
            S.Eq(u, C1 + S.Integral(S.pi - S.asin(f(2 * x)), x)),
            S.Eq(u, C1 + S.Integral(S.asin(f(2 * x)), x)),
        ],
    }[example]
    equation = equations[example]
    for _ in range(2):
        clear_cache()
        assert Factorable(SingleODEProblem(equation, u, x)).matches() is True
        if example in ("fact_12", "fact_13", "fact_14", "fact_16"):
            assert S.classify_ode(equation, u) == ("factorable", "lie_group")
        for hint in ("default", "factorable"):
            solution = S.dsolve(equation, u, hint=hint)
            if example == "fact_12":
                assert solution.dummy_eq(expected)
            else:
                assert solution == expected
            if example != "fact_18":
                assert S.checkodesol(equation, solution, u) == (True, 0)
            else:
                # The upstream functional-equation example has a known
                # checkodesol XFAIL. Verify both inverse-sine branches at
                # the derivative level without claiming a complete family.
                for branch in solution:
                    assert S.trigsimp(S.sin(S.diff(branch.rhs, x)) - f(2 * x)) == 0


def test_old_factorable_quartic_example_keeps_exact_algebraic_solution():
    from sympy_bela.sympy.core.cache import clear_cache

    x = S.Symbol("x")
    u = S.Function("f")(x)
    a0, a1, a2, a3, a4, C1 = S.symbols("a0:5 C1")
    quartic = a0 + a1 * x + a2 * x**2 + a3 * x**3 + a4 * x**4
    equation = S.diff(u, x) - quartic ** (-0.5)
    expected = S.Eq(u, C1 + S.Integral(1 / S.sqrt(quartic), x))
    for _ in range(2):
        clear_cache()
        solution = S.dsolve(equation, u, hint="nth_algebraic")
        assert solution == expected
        assert S.checkodesol(equation, solution, u) == (True, 0)


@pytest.mark.parametrize("expanded", [False, True])
def test_nonvanishing_exponential_content_does_not_split_an_ode(expanded):
    x = S.Symbol("x")
    u = S.Function("u")(x)
    equation = S.exp(x**2) * (u.diff(x) + x * u - x)
    if expanded:
        equation = S.expand_mul(equation)
    assert "factorable" not in S.classify_ode(equation, u)
    for hint in ("default", "factorable"):
        solution = S.dsolve(equation, u, hint=hint)
        assert S.checkodesol(equation, solution, u) == (True, 0)
        assert len(solution.free_symbols - {x}) == 1
        assert not solution.has(S.Integral)


@pytest.mark.parametrize("kind", ["product", "repeated", "independent", "denominator"])
def test_genuine_reductions_keep_the_factorable_hint(kind):
    x = S.Symbol("x")
    u = S.Function("u")(x)
    du = S.diff(u, x)
    equations = {
        "product": (du - u) * (du + u),
        "repeated": (du - u) ** 2,
        "independent": x * (du - u),
        "denominator": du / u,
    }
    equation = equations[kind]
    assert "factorable" in S.classify_ode(equation, u)
    solutions = S.dsolve(equation, u)
    if isinstance(solutions, S.Equality):
        solutions = [solutions]
    assert len(solutions) == (2 if kind == "product" else 1)
    for solution in solutions:
        assert S.checkodesol(equation, solution, u) == (True, 0)
