"""Pinned witnesses for scalar ODE methods that discard supplied conditions."""

import pytest
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def _problem(lib):
    x = lib.Symbol("x")
    f = lib.Function("f")(x)
    return x, f, f.diff(x) - f


def _correctness_solvers():
    return dsolve_native, sr.dsolve


@pytest.mark.parametrize("hint", ["best", "all", "all_Integral"])
def test_aggregate_methods_do_not_return_unconstrained_ivps(hint):
    x, f, _ = _problem(sr)
    ode = x * f.diff(x) - f
    options = {"hint": hint, "ics": {f.diff(x).subs(x, 1): 2}}
    for solve in _correctness_solvers():
        with pytest.raises(NotImplementedError, match="initial conditions"):
            solve(ode, f, **options)
        assert solve(ode, f, hint=hint) is not None
        assert solve(ode, f, hint="1st_linear", ics=options["ics"]) == sr.Eq(f, 2 * x)


def test_first_order_series_does_not_ignore_contradictory_slope():
    hint = "1st_power_series"
    x, f, ode = _problem(sr)
    value, slope = f.subs(x, 0), f.diff(x).subs(x, 0)
    data = {value: 2, slope: 3}
    assert ode.subs(x, 0).xreplace(data) == 1
    for solve in _correctness_solvers():
        with pytest.raises(NotImplementedError, match="initial conditions"):
            solve(ode, f, hint=hint, ics={value: 2, slope: 3})
        with pytest.raises(NotImplementedError, match="initial conditions"):
            solve(ode, f, hint=hint, ics={slope: 3})
        with pytest.raises(NotImplementedError, match="initial conditions"):
            solve(ode, f, hint=hint, ics={value: 2, f.subs(x, 1): 3})
        actual = solve(ode, f, hint=hint, ics={value: 2})
        polynomial = actual.rhs.removeO()
        assert polynomial.subs(x, 0) == polynomial.diff(x).subs(x, 0) == 2


@pytest.mark.parametrize("case", ["off-centre", "unknown-slope"])
def test_ordinary_series_does_not_claim_to_fit_data_outside_the_known_jet(case):
    x, f, _ = _problem(sr)
    ode = f.diff(x, 2) + x * f.diff(x) + f
    key, n = (f.subs(x, 1), 5) if case == "off-centre" else (f.diff(x).subs(x, 0), 1)
    opts = {"hint": "2nd_power_series_ordinary", "ics": {key: 2}, "x0": 0, "n": n}
    for solve in _correctness_solvers():
        with pytest.raises(NotImplementedError, match="initial conditions"):
            solve(ode, f, **opts)


def test_native_ordinary_series_still_enforces_data_at_the_centre():
    x, f, _ = _problem(sr)
    ode = f.diff(x, 2) + x * f.diff(x) + f
    answer = dsolve_native(
        ode, f, hint="2nd_power_series_ordinary", n=5, ics={f.subs(x, 0): 2}
    )
    polynomial = answer.rhs.removeO()
    assert polynomial.subs(x, 0) == 2
    assert (polynomial.diff(x, 2) + x * polynomial.diff(x) + polynomial).series(
        x, 0, 3
    ).removeO().expand() == 0
