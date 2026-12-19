"""Direct substitution must reject a bad jet or IVP without checkodesol."""

import pytest
import sympy as s

from just.benchmarks.cas_suite.ode_independent_replay import check_scalar


def test_truncated_jet_proves_first_wrong_coefficient():
    x, a, b = s.symbols("x a b")
    y = s.Function("y")(x)
    ode = y.diff(x, 2) + y
    polynomial = a * (1 - x**2 / 2 + x**4 / 24) + b * (x - x**3 / 6)
    candidate = s.Eq(y, polynomial + s.O(x**6))
    check = check_scalar(s, ode, y, None, candidate)
    assert check["verdict"] == "refuted"
    assert check["branches"] == [
        {
            "verdict": "refuted",
            "degree": 3,
            "coefficient": "-b/6",
            "cutoff": 4,
            "condition_residuals": [],
        }
    ]
    completed = s.Eq(y, candidate.rhs + b * x**5 / 120)
    assert check_scalar(s, ode, y, None, completed)["verdict"] == "residual-zero"


def test_shifted_jet_checks_derivative_and_value_conditions():
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x, 2)
    z = x - 2
    candidate = s.Eq(y, 3 + 2 * z + s.O(z**6, (x, 2)))
    ics = {y.subs(x, 2): 3, y.diff(x).subs(x, 2): 1}
    check = check_scalar(s, ode, y, ics, candidate, requested_centre=2)
    assert check["verdict"] == "refuted"
    assert check["branches"][0]["condition_residuals"] == ["1"]
    assert (
        check_scalar(s, ode, y, ics, candidate, requested_centre=0)["verdict"]
        == "unsupported"
    )


def test_each_exact_branch_must_satisfy_equation():
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x) - 1
    check = check_scalar(s, ode, y, None, [s.Eq(y, x), s.Eq(y, 2 * x)])
    assert [result["verdict"] for result in check["branches"]] == [
        "residual-zero",
        "refuted",
    ]
    assert check["branches"][1]["residual"] == "1"


def test_exact_trigonometric_ivp_point_refutes_wrong_slope():
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x) + s.sin(x + y) / (s.cos(x) * s.sin(y)) - 1
    ics = {y.subs(x, s.pi / 4): s.pi / 4}
    trial = s.acos(s.sqrt(2) / (2 * s.sin(2 * x)))
    check = check_scalar(s, ode, y, ics, s.Eq(y, trial))
    assert check["branches"] == [
        {"verdict": "refuted", "point": "pi/4", "residual": "1"}
    ]
    # The same expression is not admissible at a pole of its argument.
    assert (
        check_scalar(s, ode, y, {y.subs(x, 0): 0}, s.Eq(y, trial))["verdict"]
        == "unsupported"
    )


def test_analytic_coefficient_jet_is_checked_without_a_solution_recurrence():
    x, a = s.symbols("x a")
    f = s.Function("f")(x)
    ode = f.diff(x, 2) - s.exp(x) * f
    candidate = s.Eq(f, a * (1 + x**2 / 2) + s.O(x**4))
    result = check_scalar(s, ode, f, None, candidate)
    assert result["branches"][0] == {
        "verdict": "refuted",
        "degree": 1,
        "coefficient": "-a",
        "cutoff": 2,
        "condition_residuals": [],
    }


def test_analytic_jet_accepts_nonpolynomial_trial_but_not_coordinate_pole():
    x = s.Symbol("x")
    f = s.Function("f")(x)
    ode = f.diff(x, 2) + f
    for trial, verdict in ((s.tan(x), "refuted"), (s.cot(x), "unsupported")):
        solution = s.Eq(f, trial + s.O(x**6))
        assert check_scalar(s, ode, f, None, solution)["verdict"] == verdict


def test_a_divisor_introduced_by_inversion_does_not_excuse_bad_curve():
    from just.benchmarks.cas_suite.ode_independent_replay import explicit_chart_witness

    x, a = s.symbols("x a")
    f = s.Function("y")(x)
    v = f.diff(x)
    ode = a**2 * s.sqrt(x**2 + f**2) * (1 + v**2) - (x * v - f) ** 2
    trial = s.Eq(f, x * s.sqrt(x**2 - a**4) / a**2)
    report = explicit_chart_witness(s, ode, f, trial, s.Rational(5, 4), {"a": 1})
    assert report["residual"] == "1875/256"
    assert explicit_chart_witness(s, ode, f, trial, s.S.One, {"a": 1}) is None


def test_off_centre_initial_condition_does_not_hide_a_jet_refutation():
    x = s.Symbol("x")
    f = s.Function("f")(x)
    ode = f.diff(x, 2) + f
    check = check_scalar(s, ode, f, {f.subs(x, 1): 1}, s.Eq(f, x + s.O(x**6)))
    assert check["verdict"] == "refuted"
    assert check["branches"][0]["coefficient"] == "1"
    assert check["branches"][0]["unchecked_conditions"] == ["IC outside known jet"]
    assert (
        check_scalar(s, ode, f, {f.subs(x, 1): 1}, s.Eq(f, s.O(x**6)))["verdict"]
        == "unsupported"
    )


def test_real_point_can_differentiate_interior_piecewise_chart():
    from just.benchmarks.cas_suite.ode_independent_replay import explicit_chart_witness

    x = s.Symbol("x")
    f = s.Function("f")(x)
    ode = f.diff(x) - 1
    result = s.Eq(f, -s.Piecewise((x, x > 1)))
    assert (
        explicit_chart_witness(s, ode, f, result, s.Integer(2), {})["residual"] == "-2"
    )
    assert explicit_chart_witness(s, ode, f, result, s.Integer(1), {}) is None


def test_principal_power_on_a_negative_real_germ_is_not_a_real_root():
    from just.benchmarks.cas_suite.ode_independent_replay import explicit_chart_witness

    x = s.Symbol("x")
    f = s.Function("f")(x)
    q = s.Rational(2, 3)
    ode = f.diff(x) - 3 * f**q
    curve = s.Eq(f, x**3)
    witness = explicit_chart_witness(s, ode, f, curve, s.Integer(-1), {})
    assert witness["verdict"] == "refuted"
    assert s.simplify(s.sympify(witness["residual"]) - 3 * (1 - (-s.S.One) ** q)) == 0
    assert explicit_chart_witness(s, ode, f, curve, s.Integer(1), {}) is None


def test_autonomous_system_component_refutes_regular_coupled_curve():
    from just.benchmarks.cas_suite.ode_independent_replay import (
        autonomous_component_witness,
    )

    t = s.Symbol("t")
    x, y = [s.Function(name)(t) for name in ("x", "y")]
    odes = [y.diff(t) + s.sqrt(1 - y**2), x.diff(t) - x - 2 * y]
    trial_y = s.Eq(y, -s.sin(t))
    answer = [
        trial_y,
        s.Eq(x, s.exp(s.asin(s.sin(t))) + s.sqrt(1 - s.sin(t) ** 2) + s.sin(t)),
    ]
    check = autonomous_component_witness(s, odes, [x, y], answer, s.pi, {})
    assert check["residual"] == "2" and check["equation"] == 0
    assert (
        autonomous_component_witness(
            s, odes, [x, y], [trial_y, s.Eq(x, 1 / s.sin(t))], s.pi, {}
        )
        is None
    )


def test_implicit_point_requires_membership_and_regular_slope():
    from just.benchmarks.cas_suite.ode_independent_replay import implicit_point_witness

    x = s.Symbol("x")
    f = s.Function("f")(x)
    ode = f.diff(x) - 1
    trial = s.Eq(x + f, 0)
    check = implicit_point_witness(s, ode, f, trial, s.S.One, -s.S.One, {})
    assert check["residual"] == "-2"
    assert implicit_point_witness(s, ode, f, trial, s.S.One, s.S.Zero, {}) is None
    singular = s.Eq(x + f**2, 0)
    assert implicit_point_witness(s, ode, f, singular, s.S.Zero, s.S.Zero, {}) is None


def test_lambert_point_keeps_the_slope_and_rejects_the_other_sheet():
    from just.benchmarks.cas_suite.ode_independent_replay import explicit_chart_witness

    x = s.Symbol("x")
    f = s.Function("f")(x)
    curve = s.Eq(f, s.LambertW(s.E * x))
    probe = explicit_chart_witness(
        s, f.diff(x), f, curve, s.S.One, {}, lambert_value=s.S.One
    )
    assert probe["residual"] == "1/2"
    assert (
        explicit_chart_witness(
            s, f.diff(x), f, curve, s.S.One, {}, lambert_value=-s.S.One
        )
        is None
    )


def test_radical_coefficient_jet_is_checked_at_regular_ordinary_point():
    x, a = s.symbols("x a")
    f = s.Function("f")(x)
    coefficient = s.sqrt(1 + 3 * x**5 + x**6)
    ode = f.diff(x, 2) + coefficient * f
    trial = a * x * (coefficient - x**2 / 6) + s.O(x**6)
    check = check_scalar(s, ode, f, None, s.Eq(f, trial))
    assert check["branches"] == [
        {
            "verdict": "refuted",
            "degree": 3,
            "coefficient": "-a/6",
            "cutoff": 4,
            "condition_residuals": [],
        }
    ]


def test_complex_principal_power_witness_uses_the_original_power():
    from just.benchmarks.cas_suite.ode_independent_replay import explicit_chart_witness

    t = s.Symbol("t")
    f = s.Function("f")(t)
    ode = f.diff(t) - 2 * f - s.cos(t) / s.sqrt(f)
    base = (29 * s.exp(3 * t) + 3 * s.sin(t) - 9 * s.cos(t)) / 20
    chart = s.Eq(f, (-1 + s.I * s.sqrt(3)) / 2 * base ** s.Rational(2, 3))
    check = explicit_chart_witness(s, ode, f, chart, s.S.Zero, {}, complex_chart=True)
    assert check["residual"] == "-1 + sqrt(3)*I"


def test_hypergeometric_witness_rejects_lost_complex_phase():
    from just.benchmarks.cas_suite.ode_independent_replay import (
        hypergeometric_point_witness,
    )

    x, k = s.symbols("x C1")
    f = s.Function("y")(x)
    q = s.Rational(2, 3)
    ode = s.Eq(f.diff(x) - x * (f**2 - 1) ** q, 0)
    primitive = (
        f * s.exp(-s.I * s.pi * q) * s.hyper((s.S.Half, q), (3 * s.S.Half,), f**2)
    )
    assert hypergeometric_point_witness(s, ode, f, s.Eq(primitive, k + x**2 / 2))
    assert (
        hypergeometric_point_witness(s, ode, f, s.Eq(-primitive, k + x**2 / 2)) is None
    )


# -- check_scalar: a correct chart is proved and its mutants are not ----------
#
# Each case returns (ode, y, ics, candidate, expected) checks. ``expected`` is a
# verdict, ``"!verdict"`` for anything else, or the whole result dict.

SCALAR_CASES = []


def scalar_case(build):
    SCALAR_CASES.append(pytest.param(build, id=build.__name__))
    return build


@scalar_case
def implicit_principal_quadrature_without_inversion():
    x, k = s.symbols("x C1")
    y = s.Function("y")(x)
    w = s.sqrt(y)
    ode = x * s.sin(x**2) - s.cos(w) * y.diff(x) / w
    left = 2 * s.sin(w)
    right = -s.cos(x**2) / 2
    correct = s.Eq(left, k + right)
    regular = {
        "verdict": "residual-zero",
        "branches": [{"verdict": "residual-zero", "scope": "regular implicit chart"}],
    }
    return [
        (ode, y, None, correct, regular),
        (ode, y, None, s.Eq(left, k - right), "unsupported"),
        (ode, y, {y.subs(x, 1): 1}, correct, "unsupported"),
    ]


@scalar_case
def implicit_quadrature_integral_without_inversion():
    x, u, c = s.symbols("x u c")
    f = s.Function("f")(x)
    relation = s.Eq(s.Integral(1 / (u**2 - u), (u, None, f / x)), s.log(x) + c)
    regular = {
        "verdict": "residual-zero",
        "branches": [{"verdict": "residual-zero", "scope": "regular implicit chart"}],
    }
    # The implicit slope is f**2/x**2, not f**2/x.
    return [
        (x * f.diff(x) - f**2, f, None, relation, "unsupported"),
        (x**2 * f.diff(x) - f**2, f, None, relation, regular),
    ]


@scalar_case
def implicit_bernoulli_both_relations_on_principal_chart():
    x, k = s.symbols("x C1")
    y = s.Function("y")(x)
    ode = y.diff(x) - 2 * y - s.cos(x) / s.sqrt(y)
    left = y ** s.Rational(3, 2)
    right = k * s.exp(3 * x) + (3 * s.sin(x) - 9 * s.cos(x)) / 20
    return [
        (ode, y, None, s.Eq(left, right), "residual-zero"),
        (ode, y, None, s.Eq(left, -right), "unsupported"),
    ]


@scalar_case
def explicit_identity_is_not_a_sample_or_squared_residual():
    x, k = s.symbols("x C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    ode = s.tan(x) * p - y + s.cos(x)
    expected = s.Eq(y, (k + x) * s.sin(x) + s.cos(x))
    sample_only = s.Eq(y, expected.rhs + (x - s.pi / 4) ** 2)
    oriented = p - s.sqrt(1 + p**2) / s.sqrt(2)
    return [
        (ode, y, None, expected, "residual-zero"),
        (ode, y, None, sample_only, "!residual-zero"),
        (oriented, y, None, s.Eq(y, -x), "refuted"),
    ]


def _real_junction(kind):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    anchor = s.Integer(2)
    if kind == "cubic":
        ode = y.diff(x) - 3 * y ** s.Rational(2, 3)
        resting, moving = s.S.Zero, (x - anchor) ** 3
    else:
        ode = y.diff(x) + (x - s.sqrt(x**2 + 4 * y)) / 2
        resting, moving = -(x**2) / 4, ((x - anchor) ** 2 - x**2) / 4
    real = s.Eq(s.im(x), 0)
    right = real & (s.re(x) > anchor)
    curve = s.Piecewise((moving, right), (resting, real))
    data = {y.subs(x, anchor): resting.subs(x, anchor)}
    bad = s.Piecewise((-moving, right), (resting, real))
    return [
        (ode, y, data, s.Eq(y, curve), "residual-zero"),
        (ode, y, data, s.Eq(y, bad), "!residual-zero"),
        (ode, y, {y.subs(x, anchor): 7}, s.Eq(y, curve), "!residual-zero"),
    ]


@scalar_case
def real_junction_cubic_checks_both_charts_and_initial_value():
    return _real_junction("cubic")


@scalar_case
def real_junction_radical_checks_both_charts_and_initial_value():
    return _real_junction("radical")


@scalar_case
def implicit_translated_radical_same_root_in_reciprocals():
    x, k = s.symbols("x C1")
    y = s.Function("y")(x)
    w = s.sqrt(2 * x + y + 1)
    ode = y.diff(x) - 2 * w
    potential = w - s.log(1 + w)
    return [
        (ode, y, None, s.Eq(potential, k + x), "residual-zero"),
        (ode, y, None, s.Eq(potential, k - x), "unsupported"),
    ]


@scalar_case
def explicit_lambert_identity_logarithmic_offset():
    x, k = s.symbols("x C1")
    y = s.Function("y")(x)
    ratio = (x + y) / (x + 3)
    ode = (1 + y.diff(x)) * s.log(ratio) - ratio
    w = s.LambertW(s.exp(k - 1) / (x + 3))
    return [
        (ode, y, None, s.Eq(y, (x + 3) * s.exp(w + 1) - x), "residual-zero"),
        (ode, y, None, s.Eq(y, (x + 3) * s.exp(w) - x), "!residual-zero"),
    ]


@scalar_case
def implicit_half_integer_power_principal_root():
    x, k = s.symbols("x C1")
    y = s.Function("y")(x)
    ode = y.diff(x) - y ** s.Rational(3, 2)
    potential = -2 / s.sqrt(y)
    return [
        (ode, y, None, s.Eq(potential, k + x), "residual-zero"),
        (ode, y, None, s.Eq(potential, k - x), "!residual-zero"),
    ]


@scalar_case
def implicit_reciprocal_slope_original_divisor():
    x, k = s.symbols("x C1")
    y = s.Function("y")(x)
    w = s.sqrt(x**2 + y**2)
    ode = x / y.diff(x) - w + y
    return [
        (ode, y, None, s.Eq(w - y, k), "residual-zero"),
        (ode, y, None, s.Eq(w + y, k), "!residual-zero"),
        (ode, y, None, s.Eq(y**2, k), "!residual-zero"),
    ]


@scalar_case
def explicit_trigonometric_ivp_initial_value_and_equation():
    x = s.Symbol("x")
    y = s.Function("y")
    p = s.pi / 4
    ode = s.sin(x + y(x)) / (s.sin(y(x)) * s.cos(x)) + y(x).diff(x) - 1
    body = s.acos(1 / (2 * s.cos(x)))
    # Same point and first derivative, but not a solution on any neighborhood.
    bad = body + (x - p) ** 2
    return [
        (ode, y(x), {y(p): p}, s.Eq(y(x), body), "residual-zero"),
        (ode, y(x), {y(p): 0}, s.Eq(y(x), body), "refuted"),
        (ode, y(x), {y(p): p}, s.Eq(y(x), bad), "!residual-zero"),
    ]


@scalar_case
def trigonometric_quadrature_translated_drift():
    x, c = s.symbols("x C1")
    f = s.Function("f")(x)
    angle = x + f
    ode = s.cos(angle) * f.diff(x) - s.sin(angle)
    q = s.tan(angle)
    body = c + (x - f) / 2 - s.log(-1 - q) / 2 + s.log(1 + q**2) / 4
    return [
        (ode, f, None, s.Eq(body, 0), "residual-zero"),
        (ode, f, None, s.Eq(body + f, 0), "unsupported"),
        (ode + 1, f, None, s.Eq(body, 0), "unsupported"),
    ]


@scalar_case
def implicit_curve_on_an_ode_pole_is_not_verified():
    x = s.Symbol("x")
    f = s.Function("f")(x)
    ode = (f.diff(x) - x) / (f - x**2 / 2)
    # A nearby level differentiates to the same slope, but is not a pole.
    return [
        (ode, f, None, s.Eq(f - x**2 / 2, 0), "unsupported"),
        (ode, f, None, s.Eq(f - x**2 / 2, 1), "residual-zero"),
    ]


@scalar_case
def translated_root_requires_the_unsquared_relation():
    x, k = s.symbols("x C1")
    f = s.Function("y")(x)
    root = s.sqrt(x**3 - 6 * f)
    ode = f.diff(x) - x**2 / 2 - root / (x + 1)
    z = -3 * (k + s.log(x + 1))
    return [
        (ode, f, None, s.Eq(root, z), "residual-zero"),
        (ode, f, None, s.Eq(root, -z), "unsupported"),
    ]


@scalar_case
def hyperbolic_charts_reject_wrong_principal_orientation():
    x, c = s.symbols("x C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    ode = s.sqrt(1 + p**2) - x * p
    root = s.sqrt(x**2 - 1)
    q = x * s.conjugate(root)
    r, i = s.re(q), s.im(q)
    positive = s.Or(r > 0, s.And(s.Eq(r, 0), i > 0))
    negative = s.Or(r < 0, s.And(s.Eq(r, 0), i < 0))
    plus, minus = c + s.log(x + root), c + s.log(-x + root)
    correct = s.Eq(y, s.Piecewise((plus, positive), (minus, negative)))
    wrong = s.Eq(y, s.Piecewise((plus, negative), (minus, positive)))
    return [
        (ode, y, {}, correct, "residual-zero"),
        (ode, y, {}, wrong, "!residual-zero"),
    ]


def _signed(sign, positive=1):
    """residual-zero only for the sign of the original orientation."""
    return "residual-zero" if sign == positive else "!residual-zero"


@scalar_case
def signed_derivative_charts_check_the_unsquared_guard():
    x, k, c1, c2 = s.symbols("x k C1 C2")
    y = s.Function("y")(x)
    p, a = y.diff(x), y.diff(x, 2)
    c = s.cos(x + c2)
    ode = a - s.sqrt(1 - p**2)
    checks = []
    for sign in (1, -1):
        body = s.Piecewise((c1 - c, s.Eq(sign * c, s.sqrt(c**2))))
        checks.append((ode, y, {}, s.Eq(y, body), _signed(sign)))
    b = k * x + c1
    ode = k - a / (1 + p) ** s.Rational(3, 2)
    for sign in (1, -1):
        guard = s.And(s.Ne(k, 0), s.Ne(b, 0), s.Eq(sign / b, -s.sqrt(b**-2)))
        line_guard = s.And(s.Eq(k, 0), s.Ne(c1, -1))
        body = s.Piecewise((c2 - x - 4 / (k * b), guard), (c1 * x + c2, line_guard))
        checks.append((ode, y, {}, s.Eq(y, body), _signed(sign)))
    return checks


@scalar_case
def secant_and_complex_radical_charts_prove_original_residuals():
    x, c = s.symbols("x C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    sine, cosine = s.sin(y), s.cos(y)
    secant = (x - sine * cosine) * sine * p + cosine
    potential = x / cosine + sine - s.atanh(sine)
    root = s.sqrt(6 * y - x**3)
    radical = s.Eq(p + x**2 * (-2 * root + 1j) * (-0.5j), 0)
    level = -s.I * root + s.log(1 + s.I * root)
    curve, equilibrium = s.Eq(level, c - x**3), s.Eq(y, x**3 / 6 - s.Rational(1, 6))
    return [
        (secant, y, {}, [s.Eq(potential, c), s.Eq(cosine, 0)], "residual-zero"),
        (secant, y, {}, s.Eq(potential + x, c), "!residual-zero"),
        (radical, y, {}, [curve, equilibrium], "residual-zero"),
        (radical, y, {}, s.Eq(level, c + x**3), "!residual-zero"),
    ]


@scalar_case
def radial_tangent_chart_requires_the_polar_level_and_guard():
    x, a, c = s.symbols("x a C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    r = s.sqrt(x**2 + y**2)
    gap = r - a**2
    ode = a**2 * r + 2 * x * y * p + (a**2 * r - x**2) * p**2 - y**2
    guard = s.And(s.Ne(a, 0), s.Ne(r, 0), s.Ne(gap, 0), s.Ne(x, 0))
    theta, beta = s.atan(y / x), 2 * s.atan(s.sqrt(gap) / a)
    circle = s.Eq(r, a**2)
    line = s.Eq(y, s.Piecewise((c * x, s.Eq(a, 0))))
    moving = s.Eq(s.Piecewise((theta + beta, guard)), c)
    wrong = s.Eq(s.Piecewise((theta + beta / 2, guard)), c)
    return [
        (ode, y, {}, [circle, line, moving], "residual-zero"),
        (ode, y, {}, wrong, "!residual-zero"),
    ]


@scalar_case
def curvature_chart_checks_original_square_root_sign():
    x, m, c, d = s.symbols("x m C1 C2")
    y = s.Function("y")(x)
    p, a = y.diff(x), y.diff(x, 2)
    source = m * a / s.sqrt(1 + p**2) + 1 + p**2
    u = (d - x) / m
    v = s.sqrt(1 - u**2)
    checks = []
    for sign in (1, -1):
        guard = s.And(s.Ne(m, 0), s.Ne(v, 0), s.Eq(v * s.sqrt(1 + u**2 / v**2), sign))
        branch = s.Eq(y, s.Piecewise((c + m * v, guard)))
        checks.append((source, y, {}, branch, _signed(sign)))
    return checks


@scalar_case
def normalized_circle_verifies_unsquared_slope_on_guard():
    x, a, c = s.symbols("x a C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    u = x - a
    re, im = s.re(u), s.im(u)
    ode = u + p / s.sqrt(1 + p**2)
    checks = []
    for limit in (re**2 - im**2, (re**2 - im**2) ** 2):
        guard = s.Or(s.Ne(re * im, 0), limit < 1)
        for sign in (1, -1):
            candidate = s.Eq(y, s.Piecewise((c + sign * s.sqrt(1 - u**2), guard)))
            checks.append((ode, y, {}, candidate, _signed(sign)))
    return checks


@scalar_case
def guarded_homogeneous_root_checks_original_orientation():
    x, c = s.symbols("x C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    b = s.sqrt(c / x - 1)
    ode = y - x * p - x * s.sqrt(1 + p**2)
    return [
        (ode, y, {}, s.Eq(y, s.Piecewise((sign * x * b, s.re(b) > 0))), _signed(sign))
        for sign in (1, -1)
    ]


@scalar_case
def radical_linear_checks_the_lost_integrating_factor_chart():
    x, a, k = s.symbols("x a C1")
    y = s.Function("y")(x)
    r = s.sqrt(x**2 + a**2)
    source = x + r * y.diff(x) - r + y
    generic = ((k + s.log(x + r)) * (r - x), s.And(s.Ne(r, 0), s.Ne(x + r, 0)))
    guard = s.And(s.Ne(x, 0), s.Eq(x + r, 0))
    return [
        (
            source,
            y,
            {},
            s.Eq(y, s.Piecewise(generic, (x * (k + n * s.log(-x)), guard))),
            _signed(n, 2),
        )
        for n in (2, 1)
    ]


@scalar_case
def third_order_radical_checks_original_signed_orientation():
    x, c, d = s.symbols("x C1 C3")
    y = s.Function("y")(x)
    a, b = y.diff(x, 2), y.diff(x, 3)
    source = (1 - b) * s.sqrt(1 + a**2) - a * b
    t = x - d
    re, im = s.re(t), s.im(t)
    real, imag = re * (re**2 + im**2 + 1), im * (re**2 + im**2 - 1)
    body = c + t**3 / 12 + t * (1 - s.log(t)) / 2
    checks = []
    for sign in (1, -1):
        guard = s.Or(sign * real > 0, s.And(s.Eq(real, 0), sign * imag > 0))
        checks.append(
            (source, y, {}, s.Eq(y, s.Piecewise((body, guard))), _signed(sign))
        )
    return checks


@scalar_case
def homogeneous_radius_preserves_the_original_principal_root():
    x, c = s.symbols("x C1")
    y = s.Function("y")(x)
    r = s.sqrt(x**4 + x**2 * y**2)
    ode = x * y * y.diff(x) - r - y**2
    return [
        (ode, y, {}, s.Eq(r / x**2 - sign * s.log(x), c), _signed(sign))
        for sign in (1, -1)
    ]


@scalar_case
def principal_atan_drift_requires_inverse_range_guard():
    x, a, c = s.symbols("x a C1")
    y = s.Function("y")(x)
    source = y - x - a * s.atan(y.diff(x))
    u = (y - x) / a
    factor = s.sin(u) - s.cos(u)
    potential = a * (s.log(factor) - u) / 2 - x
    regular = s.And(s.Ne(a, 0), s.Ne(factor, 0))
    guard = s.And(regular, s.Eq(u, s.atan(s.tan(u))))
    fixed = s.Eq(y, x + a * s.pi / 4)
    guarded = s.Eq(s.Piecewise((potential, guard)), c)
    return [
        (source, y, {}, [fixed, guarded], "residual-zero"),
        (source, y, {}, s.Eq(s.Piecewise((potential, regular)), c), "!residual-zero"),
    ]


@scalar_case
def normalized_separation_preserves_the_unsquared_primitive():
    x, c = s.symbols("x C1")
    f = s.Function("y")(x)
    w = s.sqrt(1 + f**2)
    source = f.diff(x) - 3 * x**2 * w**3
    curve = s.Eq(f / w, c + x**3)
    return [
        (source, f, {}, [curve, s.Eq(f, s.I), s.Eq(f, -s.I)], "residual-zero"),
        (source, f, {}, s.Eq(f / w, c - x**3), "!residual-zero"),
    ]


@scalar_case
def affine_radical_verifies_each_branch_guard_after_differentiation():
    x, a, c = s.symbols("x a C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    ode = a * p - x + s.sqrt(1 + p**2)
    b = (x**2 - 2 * s.log(x)) / (4 * a) + c
    v = b.diff(x)
    singular = s.And(s.Eq(a**2, 1), s.Ne(x, 0), s.Eq(x - a * v, s.sqrt(1 + v**2)))
    r = s.sqrt(a**2 + x**2 - 1)
    g = c + (a * x**2 + x * r + (a**2 - 1) * s.log(x + r)) / (2 * (a**2 - 1))
    slope = (a * x + r) / (a**2 - 1)
    checks = []
    for sign in (-1, 1):
        guard = s.And(s.Ne(a**2, 1), s.Eq(a * slope - x, sign * s.sqrt(1 + slope**2)))
        result = s.Eq(y, s.Piecewise((b, singular), (g, guard)))
        checks.append((ode, y, {}, result, _signed(sign, -1)))
    return checks


@scalar_case
def guarded_clairaut_primitive_keeps_principal_slope_root():
    x, c = s.symbols("x C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    ode = x * p + y - 4 * s.sqrt(p)
    r = s.sqrt(4 - x * y)
    checks = []
    for z, divisor in (((2 + r) / x, x), (y / (2 + r), 2 + r)):
        body = x * z - 2 * s.log(z)
        for sign in (1, -1):
            guard = s.And(
                s.Ne(divisor, 0), s.Ne(r, 0), s.Ne(z, 0), s.Eq(z, sign * s.sqrt(z**2))
            )
            result = s.Eq(s.Piecewise((body, guard)), c)
            checks.append((ode, y, {}, result, _signed(sign)))
    return checks


@scalar_case
def implicit_affine_radical_respects_the_unsquared_guard():
    x, c = s.symbols("x C1")
    y = s.Function("y")(x)
    p = y.diff(x)
    ode = y - 2 * p - s.sqrt(1 + p**2)
    discriminant = s.sqrt(y**2 + 3)
    checks = []
    for side in (-1, 1):
        z = (2 * y + side * discriminant) / 3
        r = s.sqrt(1 + z**2)
        for sign in (-1, 1):
            guard = s.And(
                s.Ne(z, 0), s.Ne(r, 0), s.Ne(discriminant, 0), s.Eq(y - 2 * z, sign * r)
            )
            answer = s.Eq(s.Piecewise((2 * s.log(z) + s.asinh(z) - x, guard)), c)
            checks.append((ode, y, {}, answer, _signed(sign)))
    return checks


@scalar_case
def symbolic_bernoulli_verifies_the_ordered_parameter_regimes():
    x, k, n, c = s.symbols("x k n C1")
    y = s.Function("y")(x)
    ode = x * y.diff(x) - x**k * y**n - y
    lhs = s.Piecewise((y, s.Eq(n, 1)), (y ** (1 - n), True))
    head = (
        (c * x**2, s.And(s.Eq(k, 0), s.Eq(n, 1))),
        (c * x * s.exp(x**k / k), s.Eq(n, 1)),
    )
    tail = (x ** (1 - n) * (c + (1 - n) * x ** (k + n - 1) / (k + n - 1)), True)
    equilibrium = s.Eq(y, s.Piecewise((0, s.re(n) > 0)))
    checks = []
    for sign in (1, -1):
        resonance = (x ** (1 - n) * (c + sign * (1 - n) * s.log(x)), s.Eq(k, 1 - n))
        curve = s.Eq(lhs, s.Piecewise(*head, resonance, tail))
        checks.append((ode, y, {}, [curve, equilibrium], _signed(sign)))
    return checks


@pytest.mark.parametrize("build", SCALAR_CASES)
def test_check_scalar_accepts_correct_chart_and_rejects_mutant(build):
    for ode, y, ics, candidate, expected in build():
        result = check_scalar(s, ode, y, ics, candidate)
        if isinstance(expected, dict):
            assert result == expected
        elif expected.startswith("!"):
            assert result["verdict"] != expected[1:]
        else:
            assert result["verdict"] == expected


def test_guarded_system_checks_both_components_for_every_branch():
    from just.benchmarks.cas_suite.ode_independent_replay import (
        verify_principal_sine_system,
    )

    t, c1, c2 = s.symbols("t C1 C2")
    x, y = (s.Function(name)(t) for name in ("x", "y"))
    odes = [s.Eq(y.diff(t) + s.sqrt(1 - y**2), 0), s.Eq(x.diff(t) - x - 2 * y, 0)]
    a = t + c2
    sine, cosine = s.sin(a), s.cos(a)
    guard = s.Eq(cosine, s.sqrt(1 - sine**2))
    correct_x = c1 * s.exp(t) + sine + cosine
    moving = [
        s.Eq(x, s.Piecewise((correct_x, guard))),
        s.Eq(y, s.Piecewise((-sine, guard))),
    ]
    equilibria = [[s.Eq(x, c1 * s.exp(t) - 2 * b), s.Eq(y, b)] for b in (-1, 1)]
    assert verify_principal_sine_system(s, odes, [x, y], [moving, *equilibria])
    bad = [s.Eq(x, s.Piecewise((correct_x + t**2, guard))), moving[1]]
    assert not verify_principal_sine_system(s, odes, [x, y], [moving, bad, *equilibria])
