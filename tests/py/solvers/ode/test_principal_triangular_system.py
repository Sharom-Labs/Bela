"""The downstream linear solution must use the same principal sine chart."""

import sympy as sp
import sympy_bela.sympy as sr


def problem(lib):
    t = lib.Symbol("t")
    x, y = [lib.Function(name)(t) for name in ("x", "y")]
    return (
        t,
        x,
        y,
        [
            lib.Eq(lib.sqrt(1 - y**2) + y.diff(t), 0),
            lib.Eq(x.diff(t) - x - 2 * y, 0),
        ],
    )


def residuals(eqs, t, x, y, bodies, point, constants):
    substitutions = {}
    for function in (x, y):
        body = bodies[function].subs(constants)
        substitutions[function] = body.subs(t, point)
        substitutions[function.diff(t)] = body.diff(t).subs(t, point)
    return [sp.simplify(eq.lhs.xreplace(substitutions)) for eq in eqs]


def test_principal_triangular_system():
    _, x, y, eqs = problem(sr)
    result = sp.sympify(sr.srepr(sr.dsolve(eqs, [x, y])))
    t, x, y, eqs = problem(sp)
    assert len(result) == 3
    branches = [{eq.lhs: eq.rhs for eq in pair} for pair in result]
    constants = {sp.Symbol("C1"): 1, sp.Symbol("C2"): 0}
    for branch in branches:
        assert residuals(eqs, t, x, y, branch, 0, constants) == [0, 0]
    (moving,) = [branch for branch in branches if branch[y].has(t)]
    assert moving[x].subs(constants).subs(t, sp.pi) is sp.nan
    assert moving[y].subs(constants).subs(t, sp.pi) is sp.nan
    assert {branch[y] for branch in branches if branch is not moving} == {-1, 1}

    # Substitute both components symbolically on each returned chart, not
    # just at the witness. The moving bodies have one common regular arm.
    for branch in branches:
        if branch is moving:
            ((xb, xguard),) = branch[x].args
            ((yb, yguard),) = branch[y].args
            assert xguard == yguard and isinstance(xguard, sp.Equality)
            assert xguard.subs(constants).subs(t, 0) is sp.true
            guard_residual = xguard.lhs - xguard.rhs
        else:
            xb, yb = branch[x], branch[y]
            guard_residual = sp.S.Zero
        values = {x: xb, y: yb, x.diff(t): xb.diff(t), y.diff(t): yb.diff(t)}
        drift, coupling = [sp.expand(eq.lhs.xreplace(values)) for eq in eqs]
        assert drift in (guard_residual, -guard_residual)
        assert coupling == 0
