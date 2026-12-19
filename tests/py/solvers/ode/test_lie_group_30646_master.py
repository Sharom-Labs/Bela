"""#30646: matched, explicitly integrated direct and inverse Lie heuristics."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode import checkinfsol, infinitesimals


def test_complete_original_issue_30644():
    x = s.Symbol("x")
    f = s.Function("f")
    a, b, c = s.symbols("a b c")
    df = f(x).diff(x)
    assert infinitesimals(x * df - f(x) - x - x * s.exp(f(x) / x), f(x))
    assert infinitesimals(df + f(x) ** 2 - 1, f(x), hint="all")
    assert infinitesimals(df**2 + a * x * df - b * x**2 - c, f(x), hint="all")


def test_complete_original_unique_general_nonzero_D():
    x = s.Symbol("x")
    f = s.Function("f")(x)
    xi, eta = s.Function("xi")(x, f), s.Function("eta")(x, f)
    assert infinitesimals(f.diff(x) - x / f, f, hint="abaco2_unique_general") == [
        {xi: x, eta: f}
    ]


def test_complete_original_similar_inverse_match():
    x = s.Symbol("x")
    f = s.Function("f")(x)
    xi, eta = s.Function("xi")(x, f), s.Function("eta")(x, f)
    assert infinitesimals(f.diff(x) - x - s.exp(f), f, hint="abaco2_similar") == [
        {xi: s.exp(-(x**2) / 2), eta: x * s.exp(-(x**2) / 2)}
    ]
    assert infinitesimals(f.diff(x) - 1 / (f + s.exp(x)), f, hint="abaco2_similar") == [
        {xi: f * s.exp(-(f**2) / 2), eta: s.exp(-(f**2) / 2)}
    ]


@pytest.mark.parametrize("a,b,c", [(1, 1, 1), (2, 3, 1), (-1, 2, 1), (0, 2, 1)])
@pytest.mark.parametrize("inverse", [False, True])
def test_parameter_families_satisfy_determining_equation(a, b, c, inverse):
    x = s.Symbol("x")
    f = s.Function("f")(x)
    xi, eta = s.Function("xi")(x, f), s.Function("eta")(x, f)
    variable = f if inverse else x
    tau = s.exp(-s.Rational(a * c, 2) * variable**2) / b
    expected = {xi: a * f * tau, eta: tau} if inverse else {xi: tau, eta: a * x * tau}
    h = 1 / (a * f + b * s.exp(c * x)) if inverse else a * x + b * s.exp(c * f)
    equation = f.diff(x) - h
    actual = infinitesimals(equation, f, hint="abaco2_similar")
    assert actual == [expected]
    # The determining-equation checker is independent of candidate selection.
    assert checkinfsol(equation, actual, f) == [(True, 0)]


def test_negative_exponential_inverse_has_an_independent_symmetry_certificate():
    # Pinned master's partial matcher declines this inverse equation. Do not
    # falsely require completeness beyond the heuristic's actual contract, or
    # throw away the negative-exponential input: certify its symmetry directly.
    x = s.Symbol("x")
    f = s.Function("f")(x)
    xi, eta = s.Function("xi")(x, f), s.Function("eta")(x, f)
    tau = s.exp(-(f**2) / 2) / 2
    equation = f.diff(x) - 1 / (-f + 2 * s.exp(-x))
    assert checkinfsol(equation, [{xi: -f * tau, eta: tau}], f) == [(True, 0)]


def test_failed_exponential_matches_allow_inverse_fallback():
    x = s.Symbol("x")
    f = s.Function("f")(x)
    with pytest.raises(ValueError, match="Infinitesimals could not be found"):
        infinitesimals(f.diff(x), f, hint="abaco2_similar")
    # A zero/missing exponential coefficient in the direct match must not
    # prevent the inverse branch from finding the y-translation symmetry.
    xi, eta = s.Function("xi")(x, f), s.Function("eta")(x, f)
    equation = f.diff(x) - x
    actual = infinitesimals(equation, f, hint="abaco2_similar")
    assert actual == [{xi: 0, eta: 1}]
    assert checkinfsol(equation, actual, f) == [(True, 0)]
