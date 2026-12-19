"""#30512: a general Riccati solution must solve the ODE and retain a constant."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.riccati import match_riccati, solve_riccati


def test_complete_original_general_solution_cases():
    x = s.Symbol("x")
    f = s.Function("f")
    constant = s.Dummy("C0")
    cases = [
        (
            s.diff(f(x), x) - (x**2 + 3 * x * f(x) + f(x) ** 2) / x**2,
            s.Eq(f(x), (-constant * x - x * s.log(x) - x) / (constant + s.log(x))),
        ),
        (s.diff(f(x), x) + f(x) ** 2, s.Eq(f(x), 1 / (constant + x))),
        (
            s.diff(f(x), x) + f(x) ** 2 - 2 / x**2,
            s.Eq(f(x), (-constant + 2 * x**3) / (constant * x + x**4)),
        ),
    ]
    for equation, expected in cases:
        matched, coefficients = match_riccati(equation, f, x)
        assert matched
        actual = solve_riccati(f(x), x, *coefficients, gensol=True)
        assert len(actual) == 1
        assert actual[0].dummy_eq(expected, constant)
        assert s.checkodesol(equation, actual) == [(True, 0)]


def test_corrected_rational_riccati_doctest_form():
    x = s.Symbol("x")
    f = s.Function("f")
    constant = s.Symbol("C1")
    equation = -(x**4) * f(x) ** 2 + x**3 * s.diff(f(x), x) + x**2 * f(x) + 20
    actual = s.dsolve(equation, hint="1st_rational_riccati")
    assert actual == s.Eq(f(x), (4 * constant - 5 * x**9) / (x**2 * (constant + x**9)))
    assert s.checkodesol(equation, actual) == (True, 0)


@pytest.mark.parametrize("point", [-3, 2, s.Rational(1, 2)])
def test_shifted_double_pole_family_has_a_genuine_integration_constant(point):
    x = s.Symbol("coordinate")
    f = s.Function("response")
    h = x - point
    equation = s.diff(f(x), x) + f(x) ** 2 + 1 / (4 * h**2)
    matched, coefficients = match_riccati(equation, f, x)
    assert matched
    actual = solve_riccati(f(x), x, *coefficients, gensol=True)
    assert len(actual) == 1
    rhs = actual[0].rhs
    # Independent differentiation of the returned family in the original ODE,
    # not a check against another solver or a normalized master snapshot.
    assert s.cancel(s.diff(rhs, x) + rhs**2 + 1 / (4 * h**2)) == 0
    parameters = rhs.free_symbols - {x}
    assert len(parameters) == 1
    parameter = next(iter(parameters))
    assert s.diff(rhs, parameter) != 0


@pytest.mark.parametrize("coefficient", [1, 2, -1, -2])
def test_nonzero_constant_normal_forms_remain_valid(coefficient):
    x = s.Symbol("x")
    f = s.Function("f")
    actual = solve_riccati(f(x), x, coefficient, 0, -1, gensol=True)
    assert len(actual) == 1
    rhs = actual[0].rhs
    assert s.cancel(s.diff(rhs, x) + rhs**2 - coefficient) == 0
    assert len(rhs.free_symbols - {x}) == 1
