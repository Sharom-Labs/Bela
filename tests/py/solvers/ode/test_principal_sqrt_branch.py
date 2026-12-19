"""Both ODE surfaces must preserve the range of the principal square root."""

import sys

import mpmath as mp
import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native

from just.benchmarks.cas_suite.ode_verify import implicit_residual
from just.benchmarks.speed_counters import delta, reader, stamp


@pytest.mark.parametrize("native", [False, True])
@pytest.mark.parametrize("hint", ["default", "separable"])
def test_principal_square_root_ode(native, hint):
    x = sr.Symbol("x")
    y = sr.Function("f")(x)
    ode = y.diff(x) - sr.sqrt(y)
    solve = dsolve_native if native else sr.dsolve
    result = solve(ode, y, hint=hint)
    ode, branch, y = (sp.sympify(sr.srepr(expr)) for expr in (ode, result, y))
    x = y.args[0]
    (constant,) = branch.free_symbols - {x}
    assert implicit_residual(ode, branch, y, sp)
    # The old quadratic takes the value 1 at this tuple. The repaired
    # relation must reject it, while retaining the positive-slope branch.
    for sample, accepted in [(-1, False), (3, True)]:
        condition = branch.xreplace({y: sp.S.One}).subs({x: sample, constant: -1})
        assert condition == (sp.true if accepted else sp.false)


@pytest.mark.parametrize("row", [11929, 11944, 11978])
@pytest.mark.parametrize("native", [False, True])
def test_translated_square_root_keeps_unsquared_relation(row, native):
    def problem(s):
        x = s.Symbol("x")
        y = s.Function("y")(x)
        p = (x + 1) ** 2 if row == 11978 else x**3
        k = 4 if row == 11978 else 6
        b = x**2 if row == 11929 else 1 / (x + 1)
        radicand = p - k * y
        return x, y, y.diff(x) - p.diff(x) / k - b * s.sqrt(radicand), radicand

    x, y, ode, radicand = problem(sp)
    _, f, source, _ = problem(sr)
    solve = dsolve_native if native else sr.dsolve
    relation = sp.sympify(sr.srepr(solve(source, f)))
    assert relation.has(sp.sqrt(radicand))
    assert relation.lhs == sp.sqrt(radicand)
    z = relation.rhs
    assert not z.has(y)
    (c,) = z.free_symbols - {x}
    point = sp.S.One
    # Pick a regular point on each orientation of the same squared curve.
    for root in (-1, 1):
        values = sp.solve(z.subs(x, point) - root, c)
        assert len(values) == 1
        p = radicand + (4 if row == 11978 else 6) * y
        trial = (p - z.subs(c, values[0]) ** 2) / (4 if row == 11978 else 6)
        accepted = relation.subs(c, values[0]).xreplace({y: trial}).subs(x, point)
        assert accepted == (sp.true if root == 1 else sp.false)
        delta = ode.xreplace({y: trial, y.diff(x): trial.diff(x)}).subs(x, point)
        assert (sp.simplify(delta) == 0) == (root == 1)


@pytest.mark.slow
def test_separable_reduced_keeps_distinct_quartic_branches_with_bounded_work():
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = y.diff(x) + y / (x**4 * y - x)
    read = reader()
    start = stamp(read)
    solutions = sr.dsolve(ode, y, hint="separable_reduced")
    work = delta(start, read)["instructions"]
    if sys.platform == "darwin":
        assert work < 7_600_000_000
    assert len(solutions) == 4
    with mp.workdps(60):
        values = []
        for solution in solutions:
            assert solution.lhs == y
            (constant,) = solution.free_symbols - {x}
            f = sr.lambdify((x, constant), solution.rhs, "mpmath")
            for point, parameter in (
                (mp.mpf(5) / 4, 0),
                (mp.mpc(5, 1) / 4, -mp.mpf(1) / 7),
            ):
                value = f(point, parameter)
                derivative = mp.diff(lambda t: f(t, parameter), point)
                residual = derivative + value / (point**4 * value - point)
                assert abs(residual) < mp.mpf("1e-45")
            values.append(f(mp.mpf(5) / 4, 0))
        assert all(
            abs(a - b) > mp.mpf("1e-5")
            for i, a in enumerate(values)
            for b in values[:i]
        )
