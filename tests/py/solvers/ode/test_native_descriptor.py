"""Descriptor reduction preserves both equations and only one constant."""

import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def test_native_rank_one_descriptor():
    t = sr.Symbol("t")
    x, y = (sr.Function(name)(t) for name in ("x", "y"))
    d = 3 * x.diff(t) - 5 * y.diff(t)
    equations = [-d - 5 * y - 5 * t, d - 2 * x]
    solve = dsolve_native
    result = solve(equations, [x, y])
    xt, yt = (sp.sympify(sr.srepr(f)) for f in (x, y))
    answer = {sol.lhs: sol.rhs for sol in (sp.sympify(sr.srepr(r)) for r in result)}
    tt = xt.args[0]
    assert set(answer) == {xt, yt}
    assert len(set.union(*(v.free_symbols for v in answer.values())) - {tt}) == 1
    jets = {f.diff(tt): v.diff(tt) for f, v in answer.items()}
    for ode in equations:
        assert sp.simplify(sp.sympify(sr.srepr(ode)).xreplace({**answer, **jets})) == 0
