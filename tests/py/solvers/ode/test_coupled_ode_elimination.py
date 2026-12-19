"""A two-state reduction must satisfy both equations with only two constants."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("sign", [-1, 1])
def test_variable_coupling_reconstructs_other_component(solve, sign):
    t = s.Symbol("t", positive=True)
    u, v = (s.Function(name)(t) for name in ("u", "v"))
    eqs = [u.diff(t) - u / t - t * v, v.diff(t) - sign * u / t]
    sols = solve(eqs, [u, v])
    values = {eq.lhs: eq.rhs for eq in sols}
    assert values.keys() == {u, v}
    assert len(set.union(*(value.free_symbols for value in values.values())) - {t}) == 2
    for eq in eqs:
        assert s.simplify(eq.subs(values, simultaneous=True).doit()) == 0
