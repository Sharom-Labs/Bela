"""An unevaluated primitive must not lose the dependent-variable term."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_integrating_factor_preserves_exact_potential(solve):
    from just.benchmarks.cas_suite.ode_verify import symbolic

    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = y.diff(x) + sr.cos(x) * y - sr.exp(2 * x)
    answer = solve(ode, y)
    eq, candidate, func = (sp.sympify(sr.srepr(expr)) for expr in (ode, answer, y))
    result = symbolic(eq, candidate, func, {}, sp)
    assert result["passed"], result


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_affine_radical_keeps_original_principal_root(solve):
    from just.benchmarks.cas_suite.ode_verify import symbolic

    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = (sr.sqrt(x + y) + 1) * y.diff(x) + 1
    answer = solve(ode, y)
    eq, candidate, func = (sp.sympify(sr.srepr(expr)) for expr in (ode, answer, y))
    assert candidate.lhs != func
    result = symbolic(eq, candidate, func, {}, sp)
    assert result["passed"], result


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_complex_euler_slopes_are_separate_one_constant_branches(solve):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    z = x * y.diff(x)
    ode = z**2 + 3 * y * z + 3 * y**2
    solutions = solve(ode, y)
    assert len(solutions) == 2
    xx = sp.Symbol("x", positive=True)
    for solution in solutions:
        body = sp.sympify(sr.srepr(solution)).rhs.subs(sp.Symbol("x"), xx)
        assert len(body.free_symbols - {xx}) == 1
        slope = xx * body.diff(xx)
        assert sp.simplify(sp.expand(slope**2 + 3 * body * slope + 3 * body**2)) == 0


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
@pytest.mark.parametrize("direction", [-1, 1])
def test_circular_slope_root_on_both_real_charts(solve, direction):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    slope = y.diff(x)
    answer = solve(x * (sr.sqrt(1 + slope**2) + slope) - y, y)
    body = sp.sympify(sr.srepr(answer)).rhs
    xx = sp.Symbol("x")
    (constant,) = body.free_symbols - {xx}
    v = body.subs(constant, 5 * direction)
    arg = direction * sp.Integer(1)
    derivative = v.diff(xx).subs(xx, arg)
    assert (
        sp.simplify(arg * (sp.sqrt(1 + derivative**2) + derivative) - v.subs(xx, arg))
        == 0
    )
    assert v.subs(xx, 6 * direction) is sp.nan


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_expanded_circular_slope_preserves_the_pinned_chart(solve):
    x, c = sp.symbols("x C1")
    f = sp.Function("y")(x)
    slope = f.diff(x)
    ode = f - x * slope - x * sp.sqrt(1 + slope**2)

    xx = sr.Symbol("x")
    y = sr.Function("y")(xx)
    d = y.diff(xx)
    result = solve(y - xx * d - xx * sr.sqrt(1 + d**2), y)
    assert isinstance(result, sr.Equality)
    body = sp.sympify(sr.srepr(result)).rhs.subs(c, 2)
    assert body.subs(x, 1) == 1
    assert ode.xreplace({f: body, slope: body.diff(x)}).subs(x, 1) == 0


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_circle_from_normalized_slope_keeps_the_orientation(solve):
    x, a, k = sp.symbols("x a C1")
    f = sp.Function("y")(x)
    d = f.diff(x)
    ode = d / sp.sqrt(1 + d**2) + x - a
    point = sp.Rational(3, 5)

    xx, aa = sr.symbols("x a")
    y = sr.Function("y")(xx)
    slope = y.diff(xx)
    result = solve(slope / sr.sqrt(1 + slope**2) + xx - aa, y)
    assert isinstance(result, sr.Equality)
    body = sp.sympify(sr.srepr(result)).rhs.subs({a: 0, k: 0})
    assert ode.xreplace({d: body.diff(x)}).subs({a: 0, x: point}) == 0
    assert body.subs(x, 1) is sp.nan


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_atan_homogeneous_chart_does_not_periodically_extend_the_solution(solve):
    x = sp.Symbol("x")
    f = sp.Function("y")(x)
    slope = f.diff(x)
    ode = (x - sp.atan(f)) * slope + 1 + f**2

    xx = sr.Symbol("x")
    y = sr.Function("y")(xx)
    result = solve((xx - sr.atan(y)) * y.diff(xx) + 1 + y**2, y)
    curve = sp.sympify(sr.srepr(result))
    assert curve.lhs != f
    differentiated = (curve.lhs - curve.rhs).diff(x)
    assert sp.simplify(differentiated * (1 + f**2) - sp.exp(sp.atan(f)) * ode) == 0
