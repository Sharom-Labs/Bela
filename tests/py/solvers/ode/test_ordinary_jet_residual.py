"""Regression: SymPy 1.14 loses Taylor coefficients and initial data."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native

solve_native = dsolve_native


def series(module, shift, with_ics):
    x = module.Symbol("x")
    y = module.Function("y")(x)
    equation = y.diff(x, 2) + (x - shift) * y.diff(x) - y
    ics = {y.subs(x, shift): 2, y.diff(x).subs(x, shift): 3} if with_ics else None
    solve = solve_native if module is sr else module.dsolve
    return solve(equation, y, hint="2nd_power_series_ordinary", x0=shift, n=7, ics=ics)


@pytest.mark.parametrize("shift,with_ics", [(0, False), (2, True)])
def test_ordinary_jet_satisfies_original_equation_to_promised_order(shift, with_ics):
    x = sp.Symbol("x")
    t = sp.Symbol("t")
    rhs = sp.sympify(sr.srepr(series(sr, shift, with_ics))).rhs
    assert rhs.getO().point == (shift,)
    assert rhs.getO().getn() == 7
    polynomial = rhs.removeO().subs(x, t + shift)
    assert (polynomial.diff(t, 2) + t * polynomial.diff(t) - polynomial).series(
        t, 0, 5
    ).removeO().expand() == 0
    if with_ics:
        assert polynomial.subs(t, 0) == 2
        assert polynomial.diff(t).subs(t, 0) == 3


@pytest.mark.parametrize("case", ["rational", "analytic", "fractional"])
def test_frobenius_jet_satisfies_original_equation(case):
    def solve(module):
        x = module.Symbol("x")
        f = module.Function("f")(x)
        a, b, c = {
            "rational": (x * x * (1 - x * x), 2 * x, -2),
            "analytic": (x, x * (1 - x * x), module.sin(x)),
            "fractional": (2 * x, 3, -1),
        }[case]
        ode = a * f.diff(x, 2) + b * f.diff(x) + c * f
        value = module.dsolve(ode, f, hint="2nd_power_series_regular", n=6)
        return [sp.sympify(module.srepr(e)) for e in (a, b, c, value)]

    x = sp.Symbol("x")
    cutoff = 6 if case == "rational" else 5
    a, b, c, value = solve(sr)
    poly = value.rhs.removeO()
    residual = (
        (a * poly.diff(x, 2) + b * poly.diff(x) + c * poly)
        .series(x, 0, cutoff)
        .removeO()
        .expand()
    )
    assert residual == 0


def test_degenerate_bessel_shifted_euler():
    def solve(module, hint):
        x = module.Symbol("x")
        y = module.Function("y")(x)
        z = x - 1
        ode = z**2 * y.diff(x, 2) - 2 * z * y.diff(x) + 2 * y
        return sp.sympify(module.srepr(module.dsolve(ode, y, hint=hint))).rhs

    x = sp.Symbol("x")
    z = x - 1
    for hint in ("default", "2nd_linear_bessel"):
        result = solve(sr, hint)
        residual = z**2 * result.diff(x, 2) - 2 * z * result.diff(x) + 2 * result
        assert sp.simplify(residual) == 0


def test_exact_potential_preserves_cross_variable_integration_constant():
    from just.benchmarks.cas_suite.ode_verify import implicit_residual

    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = sr.log(x - y) * (y.diff(x) - 1) - 1
    solved = sr.dsolve(ode, y, hint="1st_exact")
    x_ref = sp.Symbol("x")
    y_ref = sp.Function("y")(x_ref)
    assert implicit_residual(
        sp.sympify(sr.srepr(ode)), sp.sympify(sr.srepr(solved)), y_ref, sp
    )


def test_repeated_symbolic_euler_root_preserves_forcing():
    x, a = sr.symbols("x a")
    y = sr.Function("y")(x)
    ode = x**2 * y.diff(x, 2) - x * (2 * a - 1) * y.diff(x) + a**2 * y - x ** (a + 1)
    result = sr.dsolve(ode, y)
    residual, solution = (sp.sympify(sr.srepr(expr)) for expr in (ode, result))
    x_ref, a_ref = sp.symbols("x a")
    for value in (2, sp.I):
        assert sp.checkodesol(
            residual.subs(a_ref, value), solution.subs(a_ref, value)
        ) == (True, 0)
    assert len(solution.free_symbols - {x_ref, a_ref}) == 2


def test_frobenius_analytic_jet_respects_same_center_value():
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = x * y.diff(x, 2) - (4 * x + 1) * y.diff(x) + (4 * x + 2) * y
    result = sr.dsolve(ode, y, hint="2nd_power_series_regular", ics={y.subs(x, 0): 0})
    ode_ref, result_ref, y_ref = (
        sp.sympify(sr.srepr(expr)) for expr in (ode, result, y)
    )
    assert (
        formal_jet(ode_ref, result_ref, y_ref, {y_ref.subs(sp.Symbol("x"), 0): 0}, sp)[
            "verdict"
        ]
        == "checked_jet"
    )


@pytest.mark.parametrize("native", [False, True])
def test_first_order_shifted_jet_preserves_expansion_point(native):

    solve = dsolve_native if native else sr.dsolve
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    result = solve(
        y.diff(x) - y,
        y,
        hint="1st_power_series",
        x0=2,
        n=5,
        ics={y.subs(x, 2): 3},
    )
    rhs = sp.sympify(sr.srepr(result)).rhs
    assert rhs.getO().point == (2,)
    assert rhs.getO().getn() == 5
    z = sp.Symbol("z")
    polynomial = rhs.removeO().subs(sp.Symbol("x"), z + 2).expand()
    assert polynomial.subs(z, 0) == 3
    assert (polynomial.diff(z) - polynomial).series(z, 0, 4).removeO().expand() == 0


def test_laurent_frobenius_retains_advertised_precision():
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = 3 * x**2 * y.diff(x, 2) + x * (3 * x + 7) * y.diff(x) + (6 * x + 1) * y
    result = sr.dsolve(ode, y, hint="2nd_power_series_regular", n=6)
    xr = sp.Symbol("x")
    rhs = sp.sympify(sr.srepr(result)).rhs
    assert rhs.getO() == sp.O(xr**6)
    body = rhs.removeO()
    residual = (
        3 * xr**2 * body.diff(xr, 2)
        + xr * (3 * xr + 7) * body.diff(xr)
        + (6 * xr + 1) * body
    )
    assert residual.series(xr, 0, 6).removeO().expand() == 0


def test_ordinary_jet_keeps_terms_omitted_by_upstream_reference():
    x = sp.Symbol("x")
    t = sr.Symbol("x")
    f = sr.Function("f")(t)
    jet = solve_native(
        f.diff(t, 2) + f.diff(t) - t * f, f, hint="2nd_power_series_ordinary"
    )
    rhs = sp.sympify(sr.srepr(jet)).rhs
    assert rhs.getO().getn() == 6
    poly = rhs.removeO()
    residual = (poly.diff(x, 2) + poly.diff(x) - x * poly).series(x, 0, 4)
    assert residual.removeO().expand() == 0


def test_shifted_airy_preserves_dialect_jet_and_native_center():
    x = sr.Symbol("x")
    f = sr.Function("f")(x)
    ode = f.diff(x, 2) - x * f
    opts = {"hint": "2nd_power_series_ordinary", "x0": -2}
    sx = sp.Symbol("x")
    sf = sp.Function("f")(sx)
    expected = sp.dsolve(sf.diff(sx, 2) - sx * sf, **opts)
    assert sr.srepr(sr.dsolve(ode, **opts)) == sp.srepr(expected)
    native = sp.sympify(sr.srepr(solve_native(ode, **opts))).rhs
    assert native.getO().point == (-2,)
    z = sp.Symbol("z")
    polynomial = native.removeO().subs(sx, z - 2)
    assert (
        sp.series(polynomial.diff(z, 2) - (z - 2) * polynomial, z, 0, 4)
        .removeO()
        .expand()
        == 0
    )


def test_ordinary_harmonic_jet_retains_reviewed_doctest():
    x = sr.Symbol("x")
    f = sr.Function("f")(x)
    c1, c2 = sr.symbols("C1 C2")
    expected = sr.Eq(
        f,
        c2 * x
        - c2 * x**3 / 6
        + c2 * x**5 / 120
        + c1
        - c1 * x**2 / 2
        + c1 * x**4 / 24
        + sr.O(x**6),
    )
    actual = sr.dsolve(f.diff(x, 2) + f, hint="2nd_power_series_ordinary")
    assert sr.srepr(actual) == sr.srepr(expected)
    assert sr.pretty(actual, use_unicode=False) == sr.pretty(
        expected, use_unicode=False
    )


@pytest.mark.parametrize(
    "row",
    [
        267,
        410,
        411,
        412,
        426,
        430,
        453,
        8153,
        9381,
        9399,
        9508,
        9510,
        12348,
        16863,
        25365,
    ],
)
def test_corpus_ordinary_homogeneous_jet_recurrence(row):
    """Corrected coefficients for ODEs where SymPy 1.14 is refuted."""
    from just.benchmarks.cas_suite.ode_independent_replay import check_scalar

    def expressions(s):
        x = s.Symbol("x")
        y = s.Function("y")(x)
        a, b, c = {
            267: (x + 1, -x - 2, 1),
            410: (1, 0, -1),
            411: (1, 0, -4),
            412: (1, 0, 9),
            426: (x**2 - 1, 4 * x, 2),
            430: (x**2 - 3, 2 * x, 0),
            453: (1, 0, s.exp(-x)),
            8153: (x**2, x**2, x**2),
            9381: (1, x, 1),
            9399: (1, 0, s.sin(x)),
            9508: (1, -1, 0),
            9510: (1, 2, 0),
            12348: (1, -(x**2) * (x + 1), x * (x**4 - 2)),
            16863: (1, 0, 4),
            25365: (x, -2 * x, x),
        }[row]
        return y, a * y.diff(x, 2) + b * y.diff(x) + c * y

    f, ode = expressions(sp)
    depth = {9381: 8, 9399: 8, 9508: 8, 9510: 8, 16863: 5}.get(row, 6)
    options = {"hint": "2nd_power_series_ordinary", "n": depth}
    y, sr_ode = expressions(sr)
    sol = sp.sympify(sr.srepr(sr.dsolve(sr_ode, y, **options)))
    assert sol.rhs.getO().getn() == depth
    assert check_scalar(sp, ode, f, None, sol)["verdict"] == "residual-zero"
    if row in (8153, 25365):
        native = sp.sympify(sr.srepr(solve_native(sr_ode, y, **options)))
        assert native.rhs.getO().getn() == depth
        assert check_scalar(sp, ode, f, None, native)["verdict"] == "residual-zero"


def test_reviewed_ordinary_correction_preserves_an_exact_legacy_jet():
    def solve(s):
        x = s.Symbol("x")
        f = s.Function("f")(x)
        return s.srepr(s.dsolve(f.diff(x, 2), f, hint="2nd_power_series_ordinary"))

    assert solve(sr) == solve(sp)


@pytest.mark.parametrize("row", [12319, 12357, 12689, 21176, 25277, 25279])
def test_reviewed_analytic_coefficients_without_a_pole(row):
    from just.benchmarks.cas_suite.ode_independent_replay import check_scalar

    def problem(s):
        x = s.Symbol("x")
        y = s.Function("y")(x)
        b, c = {
            12319: (0, -1 - 2 * s.tan(x) ** 2),
            12357: (s.tan(x), -(s.cos(x) ** 2)),
            12689: (0, -1 / (s.exp(x) + 1)),
            21176: (0, s.sqrt(1 + 3 * x**5 + x**6)),
            25277: (0, -2 * s.sec(x) ** 2),
            25279: (-s.tan(x), -(s.sec(x) ** 2)),
        }[row]
        return x, y, y.diff(x, 2) + b * y.diff(x) + c * y

    x, y, ode = problem(sp)
    _, f, source = problem(sr)
    answer = sp.sympify(sr.srepr(sr.dsolve(source, f)))
    assert answer.rhs.getO() == sp.O(x**6)
    assert check_scalar(sp, ode, y, None, answer)["verdict"] == "residual-zero"


def test_default_ordinary_jet_does_not_collapse_to_vacuous_order():
    def problem(module):
        x = module.Symbol("x")
        y = module.Function("y")(x)
        ode = (
            (-20 * x - 20) * y.diff(x) + (2 * x**2 + 4 * x + 5) * y.diff(x, 2) + 60 * y
        )
        return x, y, ode

    x, y, ode = problem(sp)
    _, ys, os = problem(sr)
    answer = sr.dsolve(os, func=ys, hint="2nd_power_series_ordinary", ics={})
    rhs = sp.sympify(sr.srepr(answer)).rhs
    assert rhs.getO() == sp.Order(x**6, x)
    poly = rhs.removeO()
    assert len(poly.free_symbols - {x}) == 2
    jet_residual = ode.xreplace(
        {y: poly, y.diff(x): poly.diff(x), y.diff(x, 2): poly.diff(x, 2)}
    )
    assert jet_residual.series(x, 0, 4).removeO().expand() == 0
