import pytest
import sympy as s

from just.benchmarks.cas_suite.ode_chart_audit import audit


@pytest.mark.parametrize("k", [1, 3, 7])
def test_audit_rejects_residual_value_and_sign_mutations(k):
    x = s.Symbol("x", real=True)
    y = s.Function("y")(x)
    ode = y.diff(x, 2) + k**2 * y
    good = s.sin(k * x) / k
    assert audit(ode, y, s.Eq(y, good), 0, 0, 1)[0] == "verified"
    for mutant in (good + x**2, good + x**3, good + 1, -good):
        assert audit(ode, y, s.Eq(y, mutant), 0, 0, 1)[0] == "refuted"


def test_implicit_charts_check_both_branches_and_decline_tangencies():
    x = s.Symbol("x", real=True)
    y = s.Function("y")(x)
    ode = y.diff(x, 2) + 2
    for sign in (-1, 1):
        candidate = s.Eq(s.sqrt(5 - 4 * y) / 2, s.Rational(1, 2) - sign * x)
        assert audit(ode, y, candidate, 0, 1, sign)[0] == "verified"
        assert audit(ode, y, candidate, 0, 1, -sign)[0] == "refuted"
    tangency = s.Eq((y - 1) ** 2, x**4)
    assert audit(ode, y, tangency, 0, 1, 0)[0] == "inconclusive"
    assert audit(ode, y, s.Eq(y, 1 - x**2), 0, 1, 0)[0] == "verified"


def test_equilibrium_cannot_hide_a_pole_in_the_original_equation():
    x = s.Symbol("x", real=True)
    y = s.Function("y")(x)
    candidate = s.Eq(y, 0)
    assert audit(y.diff(x, 2) + 3 * y**3, y, candidate, 0, 0, 0)[0] == "verified"
    assert audit(y.diff(x, 2) - 1 / y, y, candidate, 0, 0, 0)[0] == "refuted"
