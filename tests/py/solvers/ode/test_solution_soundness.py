"""dsolve answers must solve the equation on its whole domain, and
checkodesol must not confirm a non-solution (T0446 F11, F12, F14)."""

import random

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a")
f = s.Function("f")


def residual_at(eq, sol, values):
    """`eq` with `f(x)` replaced by the solution, evaluated numerically."""
    expr = (eq.lhs - eq.rhs) if isinstance(eq, s.Eq) else eq
    expr = expr.subs(f(x), sol.rhs).doit()
    return complex(expr.subs(values).evalf())


def assert_solves(eq, sol, order, points, params=None, seed=0):
    params = params or {}
    rng = random.Random(seed)
    constants = sorted(sol.free_symbols - {x} - set(params), key=str)
    assert len(constants) <= order
    for x0 in points:
        values = {c: s.Rational(rng.randint(-9, 9), 7) for c in constants}
        values.update(params)
        values[x] = x0
        assert abs(residual_at(eq, sol, values)) < 1e-9, (sol, values)


@pytest.mark.parametrize(
    "solution",
    [
        s.Eq(f(x), x ** s.re(a)),
        s.Eq(f(x), x ** s.re(a) * s.sin(s.log(x) * s.Abs(s.im(a)))),
    ],
)
def test_checkodesol_rejects_solution_valid_only_for_positive_symbols(solution):
    eq = x * f(x).diff(x) - a * f(x)
    assert s.checkodesol(eq, solution)[0] is not True


@pytest.mark.parametrize(
    "eq, wrong",
    [
        (f(x).diff(x) - s.Abs(x), x**2 / 2),
        (f(x).diff(x) - s.sign(x), x),
        (s.Abs(x) * f(x).diff(x) - 1, s.log(x)),
    ],
)
def test_checkodesol_rejects_primitive_valid_only_for_positive_x(eq, wrong):
    assert s.checkodesol(eq, s.Eq(f(x), wrong))[0] is not True


@pytest.mark.parametrize(
    "rhs",
    [s.Abs(x), s.sign(x), s.Heaviside(x), s.Max(0, x), s.sqrt(x**2)],
)
def test_non_smooth_forcing_is_integrated_on_both_half_lines(rhs):
    eq = f(x).diff(x) - rhs
    hints = s.classify_ode(eq, f(x))
    assert "nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients" not in hints
    if rhs.func is not s.Pow:
        assert "1st_power_series" not in hints
    try:
        sol = s.dsolve(eq, f(x))
    except NotImplementedError:
        return
    assert_solves(eq, sol, 1, [s.Rational(-3, 2), s.Rational(-1, 3), s.Rational(5, 4)])


def test_power_series_hint_refuses_non_analytic_slope():
    with pytest.raises((NotImplementedError, ValueError)):
        s.dsolve(f(x).diff(x) - s.Abs(x), f(x), hint="1st_power_series")


@pytest.mark.parametrize(
    "eq, order, params",
    [
        (x * f(x).diff(x) - a * f(x), 1, {a: 1 + 2 * s.I}),
        (f(x).diff(x) - a * f(x) / x, 1, {a: s.Rational(1, 2) - 3 * s.I}),
        (x * f(x).diff(x) - s.I * f(x), 1, {}),
        (x * f(x).diff(x) - (1 + 2 * s.I) * f(x), 1, {}),
        (x**2 * f(x).diff(x, 2) + s.I * x * f(x).diff(x) + f(x), 2, {}),
        # Real coefficients keep the conjugate-pair (sin/cos) form.
        (x**2 * f(x).diff(x, 2) + x * f(x).diff(x) + f(x), 2, {}),
        (x**2 * f(x).diff(x, 2) - x * f(x).diff(x) + 5 * f(x), 2, {}),
    ],
)
def test_euler_roots_give_exactly_order_solving_modes(eq, order, params):
    sol = s.dsolve(eq, f(x))
    constants = sol.free_symbols - {x, a}
    assert len(constants) == order
    assert_solves(eq, sol, order, [s.Rational(3), s.Rational(7, 10)], params)


def _lie_group_case(wrong=False):
    a, b, c, C1 = s.symbols("a b c C1")
    eq = f(x).diff(x) + a * f(x) - c * s.exp(b * x)
    degenerate = (-C1 + c * x) * s.exp(-a * x)
    if wrong:
        degenerate = (-C1 + 2 * c * x) * s.exp(-a * x)
    sol = s.Eq(
        f(x),
        s.Piecewise(
            (
                (-C1 * (a + b) + c * s.exp(x * (a + b))) * s.exp(-a * x) / (a + b),
                s.Ne(a, -b),
            ),
            (degenerate, True),
        ),
    )
    return eq, sol


def test_checkodesol_proves_piecewise_solution_branch_by_branch():
    # SymPy needed posify here; the residual's arms vanish under their own
    # conditions (the a = -b arm after substituting a = -b).
    eq, sol = _lie_group_case()
    assert s.checkodesol(eq, sol) == (True, 0)


def test_checkodesol_rejects_piecewise_solution_wrong_on_one_branch():
    eq, sol = _lie_group_case(wrong=True)
    assert s.checkodesol(eq, sol)[0] is not True


def test_checkodesol_proves_a_product_residual_with_one_vanishing_factor():
    c = s.Symbol("c")
    dead = s.Piecewise((a - c, s.Eq(a, c)), (0, True))
    eq = f(x).diff(x) - s.exp(-a * x) * dead
    assert s.checkodesol(eq, s.Eq(f(x), s.Symbol("C1"))) == (True, 0)
