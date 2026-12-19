"""Bernoulli quadratures must retain the principal power of y."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib, row):
    x = lib.Symbol("x")
    f = lib.Function("y")(x)
    if row == 7254:
        return x, f, f.diff(x) + f - x * f ** lib.Rational(2, 3)
    if row == 18628:
        return x, f, 3 * x * f.diff(x) + 9 * f - 2 * x * f ** lib.Rational(5, 3)
    if row == 17272:
        return x, f, f.diff(x) - 2 * f - lib.cos(x) / lib.sqrt(f)
    return x, f, f.diff(x) - f / x - x**2 * f ** lib.Rational(3, 2)


@pytest.mark.parametrize("row", [17272, 17277, 7254, 18628])
@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_bernoulli_principal_potential(solve, row):
    _, f, ode = problem(sr, row)
    returned = sp.sympify(sr.srepr(solve(ode, f)))
    branches = returned if isinstance(returned, (tuple, list)) else [returned]
    x, f, _ = problem(sp, row)
    r = {
        17272: sp.Rational(3, 2),
        17277: -sp.S.Half,
        7254: sp.Rational(1, 3),
        18628: sp.Rational(-2, 3),
    }[row]
    potentials = [answer for answer in branches if answer.lhs == f**r]
    assert len(potentials) == 1
    (potential,) = potentials
    assert all(
        answer == potential or (row != 17272 and answer == sp.Eq(f, 0))
        for answer in branches
    )
    z = potential.rhs
    rhs = {
        17272: 3 * z + 3 * sp.cos(x) / 2,
        17277: -z / (2 * x) - x**2 / 2,
        7254: (x - z) / 3,
        18628: 2 * z / x - sp.Rational(4, 9),
    }[row]
    assert sp.simplify(z.diff(x) - rhs) == 0


@pytest.mark.parametrize(
    ("degree", "solve"),
    [
        (2, dsolve_native),
        (3, dsolve_native),
        (3, sr.dsolve),
        (2, sr.dsolve),
    ],
)
def test_bernoulli_five_halves(degree, solve):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = (1 - x**degree) * y.diff(x) - (2 * x + 2) * y - y ** sr.Rational(5, 2)
    answer = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, ode = (sp.sympify(sr.srepr(e)) for e in (x, y, ode))
    assert isinstance(answer, (list, tuple)) and len(answer) == 2
    assert sp.Eq(y, 0) in answer
    (chart,) = [eq for eq in answer if eq.lhs == y ** (-sp.Rational(3, 2))]
    z = chart.rhs
    assert (
        sp.cancel((1 - x**degree) * z.diff(x) + 3 * (x + 1) * z + sp.Rational(3, 2))
        == 0
    )
    assert ode.xreplace({y: sp.S.Zero, y.diff(x): sp.S.Zero}) == 0
