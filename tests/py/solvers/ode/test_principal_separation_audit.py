"""Do not invert a first integral through a principal square-root branch."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_principal_sine_first_integral(solve):
    x = s.Symbol("x", positive=True)
    y = s.Function("y")(x)
    v = y.diff(x)
    ode = 2 * s.sqrt(x) * v - s.sqrt(1 - y**2)
    out = solve(ode, y)
    assert out.lhs != y and out.rhs != y
    implied = (out.lhs - out.rhs).diff(x)
    assert s.cancel(implied.subs(v, s.sqrt(1 - y**2) / (2 * s.sqrt(x)))) == 0


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_principal_square_root_equilibrium_matches_initial_data(solve):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x) - 2 * s.sqrt(y - 1) / 3
    assert solve(ode, y, ics={y.subs(x, 1): 1}) == s.Eq(y, 1)


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_principal_cube_root_at_equilibrium(solve):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x) - 3 * x * (y - 1) ** s.Rational(1, 3)
    assert solve(ode, y, ics={y.subs(x, 0): 1}) == s.Eq(y, 1)


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_lambert_inverse_does_not_introduce_independent_sign(solve):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    slope = y.diff(x)
    equation = (x + 2 * y) * slope - y
    curve = solve(equation, y)
    residual = (curve.lhs - curve.rhs).diff(x)
    assert residual.has(slope)
    assert s.cancel(residual.subs(slope, y / (x + 2 * y))) == 0


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("degree", [2, 3])
def test_bernoulli_keeps_principal_power(solve, degree):
    import sympy as sp

    from just.benchmarks.cas_suite.ode_verify import implicit_residual

    x = s.Symbol("x")
    y = s.Function("y")(x)
    fraction = s.Rational(1, degree)
    equation = (1 - fraction) * y.diff(x) - y + y**fraction
    curve = solve(equation, y, hint="Bernoulli")
    assert curve.lhs == y ** (1 - fraction)
    assert implicit_residual(
        sp.sympify(s.srepr(equation)),
        sp.sympify(s.srepr(curve)),
        sp.Function("y")(sp.Symbol("x")),
        sp,
    )


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("case", ["mixed", "circle", "hyperbola"])
def test_homogeneous_radical_retains_original_coordinate(solve, case):
    import sympy as sp

    from just.benchmarks.cas_suite.ode_verify import implicit_residual

    x = s.Symbol("x")
    y = s.Function("y")(x)
    radicand, multiplier = {
        "mixed": (x * y, 2),
        "circle": (4 * x**2 - y**2, 1),
        "hyperbola": (y**2 - x**2, -1),
    }[case]
    equation = x * y.diff(x) - y - multiplier * s.sqrt(radicand)
    curve = solve(equation, y)
    assert curve.has(s.sqrt(radicand))
    assert implicit_residual(
        sp.sympify(s.srepr(equation)),
        sp.sympify(s.srepr(curve)),
        sp.Function("y")(sp.Symbol("x")),
        sp,
    )


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("mixed", [False, True])
def test_radical_potential_keeps_the_original_branch(solve, mixed):
    import sympy as sp

    from just.benchmarks.cas_suite.ode_verify import implicit_residual

    x = s.Symbol("x")
    y = s.Function("y")(x)
    d = y.diff(x)
    if mixed:
        equation = (x - s.sqrt(x * y)) * d - y
    else:
        equation = x + y * d - s.sqrt(x**2 + y**2)
    out = solve(equation, y)
    assert implicit_residual(
        sp.sympify(s.srepr(equation)),
        sp.sympify(s.srepr(out)),
        sp.Function("y")(sp.Symbol("x")),
        sp,
    )


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_factored_bernoulli_keeps_principal_power(solve):
    import sympy as sp

    from just.benchmarks.cas_suite.ode_verify import implicit_residual

    x, a, b = s.symbols("x a b")
    y = s.Function("y")(x)
    ode = (x - a) * (x - b) * (y.diff(x) - s.sqrt(y)) + 2 * (a - b) * y
    solution = solve(ode, y)
    assert solution.lhs == s.sqrt(y)
    assert implicit_residual(
        sp.sympify(s.srepr(ode)),
        sp.sympify(s.srepr(solution)),
        sp.Function("y")(sp.Symbol("x")),
        sp,
    )


def test_asinh_separation_keeps_native_relation_and_dialect_inverse():
    x = s.Symbol("x")
    f = s.Function("f")(x)
    constant = s.Symbol("C1")
    ode = x * s.log(x) * f.diff(x) + s.sqrt(1 + f**2)
    rhs = constant - s.log(s.log(x))
    assert s.dsolve(ode, hint="separable") == s.Eq(f, s.sinh(rhs))
    solve = dsolve_native
    assert solve(ode, hint="separable") == s.Eq(s.asinh(f), rhs)
