"""Verified SymPy 1.14 integration bugs that bela fixes (docs/known-differences-index.md,
bugs 6 to 9, 11 and 15; docs/known-differences.md, "Deliberate divergences").

Each corrected antiderivative differentiates back to the integrand at real
and complex points inside its whole stated branch, including the witnesses
where SymPy's result fails.
"""

import cmath

import pytest
import sympy
import sympy_bela.sympy as s
from integral_answers import assert_same_or_as_good

x = s.Symbol("x")
R = s.Rational

# (integrand, corrected result, SymPy's witness in the wrong piece's region)
FIXED = [
    ("x/sqrt(2 - 3*x)", "-2*x*sqrt(2 - 3*x)/9 - 8*sqrt(2 - 3*x)/27", "-40/7 + 5*I/7"),
    (
        "x**2/sqrt(x - 1)",
        "2*x**2*sqrt(x - 1)/5 + 8*x*sqrt(x - 1)/15 + 16*sqrt(x - 1)/15",
        "-3/7 - 5*I/7",
    ),
    (
        "sqrt(x - 1)/(x + 1)",
        "2*sqrt(x - 1) + 2*sqrt(2)*asin(sqrt(2)/sqrt(x + 1))",
        "-20/7 - 5*I/7",
    ),
    ("1/(x**2*sqrt(16*x**2 - 9))", "sqrt(16*x**2 - 9)/(9*x)", "1/3 - I/5"),
    (
        "x**2*sqrt(9 - x**2)",
        (
            "-x**5/(4*sqrt(9 - x**2)) + 27*x**3/(8*sqrt(9 - x**2))"
            " - 81*x/(8*sqrt(9 - x**2)) + 81*asin(x/3)/8"
        ),
        "-40/7 - 31*I/7",
    ),
    (
        "sqrt(9 - x**2)/x",
        "sqrt(9 - x**2) + 3*log(x**2)/2 - 3*log(sqrt(1 - x**2/9) + 1)",
        "-40/7 - 31*I/7",
    ),
    (
        "sqrt(4 - 3*x**2)/x",
        "sqrt(4 - 3*x**2) + log(x**2) - 2*log(sqrt(1 - 3*x**2/4) + 1)",
        "-40/7 - 31*I/7",
    ),
    ("1/(x*sqrt(2*x - 25))", "-2*asin(5*sqrt(2)/(2*sqrt(x)))/5", "-20/7 - 13*I/7"),
    (
        "sqrt(x)*(x + 1)",
        "2*sqrt(x)*(x + 1)**2/5 - 2*sqrt(x)*(x + 1)/15 - 4*sqrt(x)/15",
        "-1/2 - I/3",
    ),
]

POINTS = [
    "29/11",
    "-29/11",
    "1/3",
    "-1/3",
    "7/2 + I/5",
    "7/2 - I/5",
    "-9 + I",
    "-9 - I",
]


def relative_error(derivative, integrand, point):
    value = {x: s.sympify(point)}
    d = complex(derivative.evalf(30, subs=value))
    f = complex(integrand.evalf(30, subs=value))
    return abs(d - f) / max(1, abs(d), abs(f))


@pytest.mark.parametrize("integrand, expected, witness", FIXED)
def test_meijer_branch_fix(integrand, expected, witness):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert_same_or_as_good(f, x, result, expected)
    derivative = s.diff(result, x)
    for point in [*POINTS, witness]:
        assert relative_error(derivative, f, point) < 1e-20, point


def test_sec_substitution_restriction():
    from sympy_bela.sympy.integrals.manualintegrate import manualintegrate

    f = s.sqrt(16 * x**2 - 9) / x
    result = manualintegrate(f, x)
    assert str(result) == "Piecewise((sqrt(16*x**2 - 9) - 3*acos(3/(4*x)), 3/4 < x))"
    derivative = s.diff(result.args[0].expr, x)
    for point in ["4/5", "1", "29/11", "9"]:
        assert relative_error(derivative, f, point) < 1e-20, point


@pytest.mark.parametrize(
    "integrand, witnesses",
    [
        ("log(x)*sqrt(x)", ["-25/11", "-2", "20/11"]),
        ("x*log(x)/sqrt(x**2 - 1)", ["3/11", "-1/11", "-2", "2"]),
    ],
)
def test_log_root_uses_the_principal_values(integrand, witnesses):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert not result.has(s.Integral)
    derivative = s.diff(result, x)
    for point in [*witnesses, *POINTS]:
        assert relative_error(derivative, f, point) < 1e-20, point


# Bug 8: Meijer-G results with a piece wrong inside its own region and no
# piece right everywhere are declined; integrate's next method answers.
# (integrand, bela result, region the result is checked on: "all" or a
# real interval)
DECLINED = [
    (
        "1/sqrt(a**2 - x**2)",
        (
            "Piecewise((-I*log(-2*x + 2*I*sqrt(a**2 - x**2)), Ne(a**2, 0)),"
            " (x*log(x)/sqrt(-x**2), True))"
        ),
    ),
    ("1/sqrt((x - I)**2 - 1)", "log(2*x + 2*sqrt(x**2 - 2*I*x - 2) - 2*I)"),
    ("x*(c + x)**(1/3)", "-3*c*(c + x)**(4/3)/4 + 3*(c + x)**(7/3)/7"),
]


@pytest.mark.parametrize("bessel", [s.besselk, s.bessely])
def test_order_zero_bessel_primitive_does_not_erase_its_sheet(bessel):
    from sympy_bela.sympy.integrals.meijerint import meijerint_indefinite

    f = bessel(0, x)
    for result in (s.integrate(f, x), meijerint_indefinite(f, x)):
        if result is not None and result != s.Integral(f, x):
            derivative = s.diff(result, x)
            # Neither point is on the integrand's branch cut; the old even
            # derivative fails after either half-turn from the right.
            for point in ("-2 + I/3", "-2 - I/3"):
                assert relative_error(derivative, f, point) < 1e-20


PARAMETERS = ["7/5", "-9/7", "6/5 + 3*I/4", "-6/5 - 3*I/4", "-1/2 + 2*I"]


@pytest.mark.parametrize("integrand, expected", DECLINED)
def test_declined_meijer_result(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert_same_or_as_good(f, x, result, expected)
    expr = result.args[0].expr if isinstance(result, s.Piecewise) else result
    derivative = s.diff(expr, x)
    params = sorted(f.free_symbols - {x}, key=str)
    points = [
        {x: s.sympify(p), **{q: s.sympify(v) for q in params}}
        for p in POINTS
        for v in PARAMETERS
    ]
    for point in points:
        d = complex(derivative.evalf(30, subs=point))
        g = complex(f.evalf(30, subs=point))
        assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# Every SymPy piece fails inside its own region (the splitting-point shift
# writes log(x - 1) as log(1 - x) + I*pi); repair.rs's logarithm-over-linear
# rule gives log(u)*log(1 - u/u0) + polylog(2, u/u0), right on the whole
# plane (Apostol #156). With a symbolic shift (u0 may be 0) it stays
# unevaluated rather than wrong.
LOG_LINEAR = [
    ("log(x)/(1 + x)", "log(x)*log(x + 1) + polylog(2, -x)"),
    ("log(x)/(x + 2)", "log(x)*log(x/2 + 1) + polylog(2, -x/2)"),
    ("log(2*x)/(x + 1)", "log(2*x)*log(x + 1) + polylog(2, -x)"),
]


@pytest.mark.parametrize("integrand, expected", LOG_LINEAR)
def test_log_over_linear_repair(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert str(result) == expected
    _check_everywhere(f, result)


@pytest.mark.parametrize(
    "parameter, point",
    [
        ("-1", "12/11"),  # Stewart #136's stored witness
        ("-1", "-12/11"),
        ("1", "1/3"),
        ("1/2 + I", "2/3 - I/5"),
        ("I", "I/3 + 1/5"),
        ("0", "-1/3"),
        ("0", "2/3 + I/5"),
    ],
)
def test_quadratic_root_moment_keeps_the_original_root(parameter, point):
    a = s.Symbol("a")
    f = x**2 / (a**2 - x**2) ** R(3, 2)
    result = s.integrate(f, x)
    assert not result.has(s.Integral)
    value = {a: s.sympify(parameter), x: s.sympify(point)}
    got = complex(s.diff(result, x).evalf(40, subs=value))
    expected = complex(f.evalf(40, subs=value))
    assert abs(got - expected) < 1e-20 * max(1, abs(expected))


# A symbolic shift: u0 = -a may vanish, so the a = 0 case gets its own
# piece, log(x)**2/2.
def test_log_over_symbolic_linear():
    a = s.Symbol("a")
    f = s.log(x) / (x + a)
    result = s.integrate(f, x)
    assert str(result) == (
        "Piecewise((log(x)*log(1 + x/a) + polylog(2, -x/a), Ne(a, 0)),"
        " (log(x)**2/2, True))"
    )
    _check_everywhere(f, result.args[0].expr, a)
    _check_everywhere(s.log(x) / x, result.args[1].expr)


# Bug 9: meijerint's x*meijerg(..., x**4)/(4*sqrt(pi)) is right only for
# Abs(arg(x)) < pi/4 and on the real line (Welz #14, #15). repair.rs's
# nested-square-root rule is right for every choice of the square roots.
NESTED_SQRT = [
    (
        "sqrt(x**2 + sqrt(x**4 + 1))/sqrt(x**4 + 1)",
        "sqrt(2)*atanh(sqrt(2)*x/sqrt(x**2 + sqrt(x**4 + 1)))/2",
    ),
    (
        "sqrt(-x**2 + sqrt(x**4 + 1))/sqrt(x**4 + 1)",
        "sqrt(2)*atan(sqrt(2)*x/sqrt(-x**2 + sqrt(x**4 + 1)))/2",
    ),
]


@pytest.mark.parametrize("integrand, expected", NESTED_SQRT)
def test_nested_sqrt_repair(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert str(result) == expected
    _check_everywhere(f, result)


# Right only for positive parameters (meijerint's polar assumption):
# meijerint_indefinite returns the result only under that condition.
CONDITIONAL = [
    (
        "x**2/(a**2 - x**2)**(3/2)",
        (
            "Piecewise((-asin(x/a) + x/(a*sqrt(1 - x**2/a**2)), 0 < a),"
            " (Integral(x**2/(a**2 - x**2)**(3/2), x), True))"
        ),
    ),
]


@pytest.mark.parametrize("integrand, expected", CONDITIONAL)
def test_positive_parameter_condition(integrand, expected):
    from sympy_bela.sympy.integrals.meijerint import meijerint_indefinite

    a = s.Symbol("a")
    f = s.sympify(integrand)
    result = meijerint_indefinite(f, x)
    assert str(result) == expected
    assert result.subs(a, -1).has(s.Integral)
    assert result.subs(a, 0).has(s.Integral)
    derivative = s.diff(result, x)
    for p in POINTS:
        for v in ["7/5", "5/7", "9/2"]:
            point = {x: s.sympify(p), a: s.sympify(v)}
            d = complex(derivative.evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# Bug 9: Meijer-G results that treat x as polar (right only near the
# positive real axis) are rebuilt by power substitution or with the lower
# gamma function's polar factor kept apart (meijer/repair.rs).
y = s.Symbol("y")
REPAIRED = [
    ("1/(x*sqrt(x**2 + 3))", None),
    (
        "exp(x**3)",
        "x*gamma(1/3)*lowergamma(1/3, -x**3)/(9*(-x**3)**(1/3)*gamma(4/3))",
    ),
    (
        "x*exp(x**3)",
        "2*x**2*gamma(2/3)*lowergamma(2/3, -x**3)/(9*(-x**3)**(2/3)*gamma(5/3))",
    ),
    (
        "exp(y*x**3)",
        "x*gamma(1/3)*lowergamma(1/3, -x**3*y)/(9*(-x**3*y)**(1/3)*gamma(4/3))",
    ),
    (
        "sqrt(x)*exp(x**2)",
        "3*x**(3/2)*gamma(3/4)*lowergamma(3/4, -x**2)/(8*(-x**2)**(3/4)*gamma(7/4))",
    ),
    (
        "exp(-x**3)",
        "x*gamma(1/3)*lowergamma(1/3, x**3)/(9*(x**3)**(1/3)*gamma(4/3))",
    ),
    (
        "erf(x**3)",
        (
            "-2*x**4*gamma(2/3)*lowergamma(2/3, x**6)/(3*sqrt(pi)*(x**6)**(2/3)*gamma(5/3))"
            " + 2*x*erf(x**3)*gamma(2/3)/(3*gamma(5/3))"
        ),
    ),
    (
        "1/(x*sqrt(x**4 + 1))",
        (
            "Piecewise((-acoth(sqrt(x**4 + 1))/2, 1 < Abs(x**4 + 1)),"
            " (-atanh(sqrt(x**4 + 1))/2, True))"
        ),
    ),
    ("1/(x*sqrt(1 - x**2))", "-acosh(1/sqrt(x**2))"),
    ("asec(x)", "x*asec(x) - acosh(sqrt(x**2))"),
    ("acsc(x)", "x*acsc(x) + acosh(sqrt(x**2))"),
    ("asin(x)/x**2", "-acosh(1/sqrt(x**2)) - asin(x)/x"),
    (
        "1/(x**3*sqrt(x**2 - 16))",
        "sqrt(1 - 16/x**2)/(32*sqrt(x**2)) - asin(4/sqrt(x**2))/128",
    ),
    # u = x**5, the gcd of 4 + 1 and 10 (Stewart #363); meijerint's own
    # result in u is wrong too, manualintegrate's is right.
    ("x**4/sqrt(x**10 - 2)", "log(2*x**5 + 2*sqrt(x**10 - 2))/5"),
    # Bronstein #3: SymPy's -asinh(x**(-4))/4 is wrong for non-real x.
    (
        "1/(x*sqrt(x**8 + 1))",
        "log(sqrt(x**8 + 1) - 1)/8 - log(sqrt(x**8 + 1) + 1)/8",
    ),
    # Used to hang probing 1 - erf(192) (bug 9 table).
    (
        "erfc(x**2)",
        (
            "3*x**3*gamma(3/4)*lowergamma(3/4, x**4)/(4*sqrt(pi)*(x**4)**(3/4)*gamma(7/4))"
            " - 3*x*erf(x**2)*gamma(3/4)/(4*gamma(7/4)) + x*gamma(1/4)/(4*gamma(5/4))"
        ),
    ),
]

REPAIR_POINTS = [*POINTS, "-3/11", "-9/55 + 12*I/55", "9/55 + 12*I/55", "-3/7 - 5*I/7"]


@pytest.mark.parametrize("integrand, expected", REPAIRED)
def test_polar_x_repair(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert not result.has(s.Integral)
    if expected is not None:
        assert_same_or_as_good(f, x, result, expected)
    pieces = result.args if isinstance(result, s.Piecewise) else [(result, True)]
    for expr, cond in pieces:
        derivative = s.diff(expr, x)
        for p in REPAIR_POINTS:
            for v in ["7/5", "-9/7", "6/5 + 3*I/4"]:
                point = {x: s.sympify(p), y: s.sympify(v)}
                if cond is not True and cond.subs(point) is not s.true:
                    continue
                d = complex(derivative.evalf(30, subs=point))
                g = complex(f.evalf(30, subs=point))
                if not cmath.isfinite(g):
                    continue  # exp(y*x**3) overflows a double here
                assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# Bug 11: risch reads log(a**b) as b*log(a), which differs from it by a
# step function 2*pi*I*k(x) unless b is real and a positive or |b| <= 1.
# bela integrates with log(a**b) = b*log(a) + C, C held constant, then puts
# C = log(a**b) - b*log(a) back (risch/logpow.rs).
LOG_POWERS = [
    ("log(x**x)", "-x**2*log(x)/2 - x**2/4 + x*log(x**x)"),
    ("x*log(x**x)", "-x**3*log(x)/6 - x**3/9 + x**2*log(x**x)/2"),
    # Already right (risch's back-substitution restores log(x**y)).
    ("log(x**y)", "-x*y + x*log(x**y)"),
    # An identity: unchanged.
    ("log(sqrt(x))", "x*log(sqrt(x)) - x/2"),
]

LOG_POINTS = [*REPAIR_POINTS, "-29/11", "123/55 + 164*I/55", "-5 + 3*I", "-7/2"]


@pytest.mark.parametrize("integrand, expected", LOG_POWERS)
def test_log_power_constant(integrand, expected):
    from sympy_bela.sympy.integrals.risch import risch_integrate

    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert str(result) == expected
    assert risch_integrate(f, x) == result
    derivative = s.diff(result, x)
    for p in LOG_POINTS:
        for v in ["7/5", "-9/7", "6/5 + 3*I/4"]:
            point = {x: s.sympify(p), y: s.sympify(v)}
            d = complex(derivative.evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


def test_log_power_squared():
    f = s.log(x**x) ** 2
    derivative = s.diff(s.integrate(f, x), x)
    for p in LOG_POINTS:
        point = {x: s.sympify(p)}
        d = complex(derivative.evalf(30, subs=point))
        g = complex(f.evalf(30, subs=point))
        assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# Bug 8: a single Meijer-G expression with parameters, wrong for real x even
# when the parameters are positive, is declined like a Piecewise (repair
# first): Hearn #181, #186 and #206 stay unevaluated, Timofeev #53 gets the
# power substitution u = x**2.
@pytest.mark.parametrize(
    "integrand, var",
    [
        ("sqrt(a + b*x)/x**2", "x"),
        ("1/(x**2*sqrt(a + b*x))", "x"),
        ("1/(r*sqrt(2*h*r**2 - alpha**2 - epsilon**2))", "r"),
    ],
)
def test_parametric_expression_generic_piece(integrand, var):
    # T0800: these used to be declined; the generic piece now differentiates back
    # to the integrand for real and complex parameters on both sides of the cuts.
    f = s.sympify(integrand)
    v = s.Symbol(var)
    F = s.integrate(f, v)
    assert not F.has(s.Integral)
    general = F.args[-1].expr if isinstance(F, s.Piecewise) else F
    a, b, h, alpha, epsilon = s.symbols("a b h alpha epsilon")
    for av, bv in [("9/7", "5/3"), ("-9/7", "-1/2"), ("3*I/2", "2*I")]:
        for xv in ["1/2 + 3*I/10", "-7/5", "5/2"]:
            point = {
                v: s.sympify(xv),
                a: s.sympify(av),
                b: s.sympify(bv),
                h: s.Rational(3, 2),
                alpha: s.Rational(1, 3),
                epsilon: s.Rational(1, 5),
            }
            d = complex(s.diff(general, v).evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(g)) < 1e-20


def test_parametric_power_substitution():
    a = s.Symbol("a")
    f = 1 / (x * s.sqrt(a**2 + x**2))
    result = s.integrate(f, x)
    assert not result.has(s.Integral)
    _check_everywhere(f, result, a)
    _check_everywhere(f.subs(a, 0), result.subs(a, 0))


def _check_everywhere(f, result, param=None):
    derivative = s.diff(result, x)
    values = PARAMETERS if param is not None else [None]
    for p in REPAIR_POINTS:
        for v in values:
            point = {x: s.sympify(p)}
            if param is not None:
                point[param] = s.sympify(v)
            d = complex(derivative.evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# Bug 8: a piece without a fast derivative (manualintegrate's
# Piecewise(...)/2) counted as never right, so the repair for Timofeev #50 was
# rejected; SymPy's acosh/asin Piecewise is wrong for non-real x.
def test_piecewise_product_repair():
    a = s.Symbol("a")
    f = x / s.sqrt(a**4 - x**4)
    result = s.integrate(f, x)
    expected = (
        "Piecewise((-I*log(-2*x**2 + 2*I*sqrt(a**4 - x**4)), Ne(a**4, 0)),"
        " (x**2*log(x**2)/sqrt(-x**4), True))/2"
    )
    assert_same_or_as_good(f, x, result, expected)
    generic = result.atoms(s.Piecewise).pop()
    _check_everywhere(f, result.subs(generic, generic.args[0].expr), a)


# Bug 8: unexpanded meijerg/hyper results are evaluated at the probes.
def test_meijerg_result_repaired():
    f = s.asin(x) / (x**2 + 1) ** R(3, 2)
    result = s.integrate(f, x)
    expected = "x*asin(x)/sqrt(x**2 + 1) - asin(sqrt(2)*sqrt(x**2 + 1)/2)"
    assert_same_or_as_good(f, x, result, expected)
    _check_everywhere(f, result)


def test_hyper_result_declined():
    a = s.Symbol("a")
    f = s.sqrt(x + s.sqrt(a**2 + x**2)) / x
    assert_same_or_as_good(f, x, s.integrate(f, x), s.Integral(f, x))


def test_trig_substitution_skips_nonreal_coefficients():
    # docs/known-differences-index.md, bug 19 (Welz #11): SymPy compares `-I` with 0 in
    # manualintegrate's trig substitution and raises TypeError.
    import sympy

    sx = sympy.Symbol("x")
    with pytest.raises(TypeError, match="non-real"):
        sympy.integrate(1 / ((sx + 1) ** 2 * sympy.sqrt(sx**2 - sympy.I)), sx)
    f = 1 / ((x + 1) ** 2 * s.sqrt(x**2 - s.I))
    assert_same_or_as_good(f, x, s.integrate(f, x), s.Integral(f, x))


# Bug 8, mixed-sign parameters: meijerint's polar parameters make
# -sqrt(1 + d*x**2/c)/(sqrt(c)*x) right only for c > 0; its rewrite with
# each (N/D)**e written N**e*D**(-e) is right for every sign.
MIXED_SIGN = [
    ("1/(x**2*sqrt(c + d*x**2))", "-sqrt(c + d*x**2)/(c*x)"),
    ("(a + c*x**2)**(-3/2)", "x/(a*sqrt(a + c*x**2))"),
]


@pytest.mark.parametrize("integrand, expected", MIXED_SIGN)
def test_mixed_sign_parameters(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert_same_or_as_good(f, x, result, expected)
    names = sorted(str(v) for v in f.free_symbols if v != x)
    syms = [s.Symbol(n) for n in names]
    derivative = s.diff(result, x)
    for p in REPAIR_POINTS:
        for values in [("7/5", "-9/7"), ("-7/5", "9/7"), ("3/5 + I", "-2 + I/3")]:
            point = {x: s.sympify(p)}
            point.update({v: s.sympify(w) for v, w in zip(syms, values)})
            d = complex(derivative.evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# Bug 21: the b = 0 piece of the Risch result keeps exp(a).
def test_risch_degenerate_piece():
    a, b = s.symbols("a b")
    for f, expected in [
        (
            x * s.exp(a + b * x),
            "Piecewise(((b*x - 1)*exp(a + b*x)/b**2, Ne(b**2, 0)), (x**2*exp(a)/2, True))",
        ),
        (
            x * s.sqrt(s.exp(a + b * x)),
            (
                "Piecewise(((2*b*x - 4)*sqrt(exp(a + b*x))/b**2, Ne(b**2, 0)),"
                " (x**2*sqrt(exp(a))/2, True))"
            ),
        ),
    ]:
        result = s.integrate(f, x)
        assert_same_or_as_good(f, x, result, expected)
        assert result.subs(b, 0).has(s.exp(a))


# Bug 22: algebraic numerator coefficients (Rubi 1.2.3.3 #33).
def test_ratint_algebraic_numerator():
    f = (3 - 2 * s.sqrt(3) + (s.sqrt(3) - 3) * x**4) / (1 - x**4 + x**8)
    result = s.integrate(f, x)
    assert not result.has(s.Integral)
    _check_everywhere(f, result)


# Bug 6 with a parameter (Rubi 5.6.1 #85, 5.6.2 #14): the `True` piece is
# right everywhere; it used to fail only at probes on the integrand's own
# branch cut (complex c times complex x real), so the wrong `Abs` piece was
# kept.
CUT_PROBE = [
    ("1/sqrt(1 - 1/(c**2*x**2))", "x*sqrt(1 - 1/(c**2*x**2))"),
    ("1/(x**2*sqrt(1 - x**2/a**2))", "-sqrt(1 - x**2/a**2)/x"),
    ("x*acsc(c*x)", "x**2*acsc(c*x)/2 + x*sqrt(1 - 1/(c**2*x**2))/(2*c)"),
    ("acsc(a/x)/x**3", "-acsc(a/x)/(2*x**2) - sqrt(1 - x**2/a**2)/(2*a*x)"),
]


@pytest.mark.parametrize("integrand, expected", CUT_PROBE)
def test_parametric_piece_dropped_despite_cut_probes(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert_same_or_as_good(f, x, result, expected)
    (p,) = [v for v in f.free_symbols if v != x]
    derivative = s.diff(result, x)
    for xv in ["-9/55 + 12*I/55", "9/55 - 12*I/55", "3/11", "-41/11", "5/2 + 7*I/3"]:
        for pv in ["9/7", "-9/7", "-3/5 + 4*I/5", "3/5 + I"]:
            point = {x: s.sympify(xv), p: s.sympify(pv)}
            d = complex(derivative.evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# Bug 9, binomial repair: x**m*(a + b*x**n)**p with m + 1 + n*(p + 1) = 0.
# The parametric ones were unevaluated (SymPy's result for the first,
# `-a*sqrt(-1 + x**2/a**2)/(3*x**3) + ...`, is right only for a > 0).
BINOMIAL = [
    ("(-a**2 + x**2)**(1/2)/x**4", "(-a**2 + x**2)**(3/2)/(3*a**2*x**3)"),
    ("1/sqrt(a + b/x**2)", "x*sqrt(a + b/x**2)/a"),
    ("1/sqrt(1 - 1/x**2)", "x*sqrt(1 - 1/x**2)"),
    ("1/sqrt(1 + 1/x**2)", "x*sqrt(1 + x**(-2))"),
]


@pytest.mark.parametrize("integrand, expected", BINOMIAL)
def test_binomial_repair(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    # This chart has a separate a=0 fiber, so a generic formula is not
    # the entire answer. Check the derivative on both sides of that fiber.
    has_zero_fiber = integrand == BINOMIAL[0][0]
    if not has_zero_fiber:
        assert_same_or_as_good(f, x, result, expected)
    params = sorted((v for v in f.free_symbols if v != x), key=str)
    if params:
        derivative = s.diff(result, x)
        for xv in REPAIR_POINTS:
            for values in [("7/5", "-9/7"), ("-7/5", "9/7"), ("3/5 + I", "-2 + I/3")]:
                point = {x: s.sympify(xv)}
                point.update(dict(zip(params, map(s.sympify, values))))
                d = complex(derivative.evalf(30, subs=point))
                g = complex(f.evalf(30, subs=point))
                assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point
        if has_zero_fiber:
            (a,) = params
            at_zero = result.subs(a, 0)
            assert not at_zero.has(s.zoo, s.nan)
            for xv in (-2, 2):
                assert at_zero.diff(x).subs(x, xv) == f.subs({a: 0, x: xv})
        return
    _check_everywhere(f, result)
    # SymPy's sqrt(x**2 + 1) has the wrong sign for x < 0.
    if "+" in integrand:
        assert (
            abs(complex(s.diff(result, x).subs(x, -1)) - complex(f.subs(x, -1))) < 1e-12
        )


# Bug 8, negative parameters: right only for a > 0, so meijerint answers
# under that condition and integrate leaves the integral unevaluated.
def test_negative_parameter_conditional():
    from sympy_bela.sympy.integrals.meijerint import meijerint_indefinite

    a = s.Symbol("a")
    f = x**2 * (a + x**6) ** R(1, 3)
    # T0800: the branch-preserving form is valid for every nonzero a, not only a > 0.
    whole = s.integrate(f, x)
    assert not whole.has(s.Integral)
    general = whole.args[0].expr
    for av in ["9/7", "-9/7", "3*I/2"]:
        for xv in ["1/2 + 3*I/10", "-7/5", "5/2"]:
            point = {x: s.sympify(xv), a: s.sympify(av)}
            d = complex(s.diff(general, x).evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(g)) < 1e-20
    m = meijerint_indefinite(f, x)
    assert m.args[0].cond == (a > 0)
    F = m.args[0].expr
    for xv in ["1/2 + 3*I/10", "-7/5", "2 - I"]:
        point = {x: s.sympify(xv), a: s.Rational(9, 7)}
        d = complex(s.diff(F, x).evalf(30, subs=point))
        g = complex(f.evalf(30, subs=point))
        assert abs(d - g) / max(1, abs(g)) < 1e-20


# heurisch_wrapper: no piece for a = b = 0, where the integrand is zoo.
def test_heurisch_drops_undefined_case():
    a, b = s.symbols("a b")
    result = s.integrate(1 / (a + b * s.sin(x)), x)
    assert not result.has(s.zoo)
    assert [str(c) for _, c in result.args] == [
        "Eq(a, 0)",
        "Eq(a, -b)",
        "Eq(a, b)",
        "True",
    ]


# Bug 27: undecidable Mellin strip ordering is no transform, not a crash.
def test_mellin_strip_order_no_crash():
    a, b, c, d, m = s.symbols("a b c d m")
    result = s.integrate((c + d * x) ** m * s.uppergamma(3, a + b * x), x)
    assert result.has(s.Integral)


# Bug 8, negative parameters: x**m*(a + x**6)**p with the power
# substitution u = x**3 and manualintegrate's log form for 1/sqrt(a + u**2),
# right for every a (SymPy's asinh(x**3/sqrt(a))/3 only for a > 0).
POWER_SUBSTITUTION = [
    (
        "x**2/sqrt(a + x**6)",
        "Piecewise((log(2*x**3 + 2*sqrt(a + x**6)), Ne(a, 0)), (x**3*log(x**3)/sqrt(x**6), True))/3",
    ),
    (
        "x**2*sqrt(a + x**6)",
        (
            "a*Piecewise((log(2*x**3 + 2*sqrt(a + x**6)), Ne(a, 0)),"
            " (x**3*log(x**3)/sqrt(x**6), True))/6 + x**3*sqrt(a + x**6)/6"
        ),
    ),
    (
        "x/sqrt(a + x**4)",
        "Piecewise((log(2*x**2 + 2*sqrt(a + x**4)), Ne(a, 0)), (x**2*log(x**2)/sqrt(x**4), True))/2",
    ),
]


@pytest.mark.parametrize("integrand, expected", POWER_SUBSTITUTION)
def test_power_substitution_for_every_parameter(integrand, expected):
    a = s.Symbol("a")
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert str(result) == expected
    derivative = s.diff(result, x)
    for xv in REPAIR_POINTS:
        for av in ["7/5", "-9/7", "3/5 + I", "-2 - I/3"]:
            point = {x: s.sympify(xv), a: s.sympify(av)}
            d = complex(derivative.evalf(30, subs=point))
            g = complex(f.evalf(30, subs=point))
            assert abs(d - g) / max(1, abs(d), abs(g)) < 1e-20, point


# b**f(x) as exp(f(x)*log(b)) once every method fails (unevaluated in
# SymPy 1.14); exact by the definition of the principal power.
POWER_AS_EXP = [
    ("2**(-x**2)", "sqrt(pi)*erf(x*sqrt(log(2)))/(2*sqrt(log(2)))"),
    (
        "2**(-x**2)*x**2",
        "sqrt(pi)*erf(x*sqrt(log(2)))/(4*log(2)**(3/2)) - x/(2*2**(x**2)*log(2))",
    ),
    ("2**sqrt(x)", "2**(sqrt(x))*(2*sqrt(x)*log(2) - 2)/log(2)**2"),
]


@pytest.mark.parametrize("integrand, expected", POWER_AS_EXP)
def test_power_base_as_exp(integrand, expected):
    f = s.sympify(integrand)
    result = s.integrate(f, x)
    assert_same_or_as_good(f, x, result, expected)
    _check_everywhere(f, result)
    # A power the methods handle keeps its answer.
    assert str(s.integrate(x * 2 ** (-(x**2)), x)) == "-1/(2*2**(x**2)*log(2))"


def test_float_power_base_as_exp():
    result = s.integrate(s.Float("2.0") ** s.exp(x), x)
    assert result == s.Ei(s.log(s.Float("2.0")) * s.exp(x))
    reference_x = sympy.Symbol("x")
    derivative = sympy.diff(sympy.sympify(str(result)), reference_x)
    integrand = sympy.Float("2.0") ** sympy.exp(reference_x)
    for point in (-2, -0.5, 0.5, 2, 0.5 + 0.2j):
        actual = complex(derivative.evalf(40, subs={reference_x: point}))
        expected = complex(integrand.evalf(40, subs={reference_x: point}))
        assert abs(actual - expected) / max(1, abs(expected)) < 1e-14


@pytest.mark.parametrize(
    "integrand_source",
    [
        "exp(x)*(x+1)**(1/Symbol('y'))",
        "x+exp(x)*(x+100)**(Symbol('k',integer=True)/Symbol('y'))",
        "Rational(209,2)*Float('0.1',60)/-2*Symbol('r',real=True)+exp(x-7)*(x+100)**(Symbol('k',integer=True)/Symbol('y'))",
    ],
)
def test_mellin_strip_crash_fuzz_witnesses(integrand_source):
    import sympy

    reference = sympy.sympify(integrand_source)
    reference_x = sympy.Symbol("x")
    with pytest.raises(AttributeError, match="LazyExceptionMessage.*startswith"):
        sympy.integrate(reference, reference_x)

    native = s.integrate(s.sympify(integrand_source), x)
    # Check in the independent engine, not the implementation under test.
    # For retained Integrals this is the fundamental theorem; the third
    # witness is an explicit incomplete-gamma antiderivative.
    independent = sympy.sympify(s.srepr(native))
    assert sympy.simplify(sympy.diff(independent, reference_x) - reference) == 0


@pytest.mark.parametrize(
    "primitive",
    [
        "log(3*x**2)**2*log(x)",
        "x*log(5/x**2)*log(x)",
        "exp(x)*log(x)*log(x**2*exp(-x)) + log(-2*x)**2",
        "log(log(3*x**2))*log(2*x)",
        "(x + log(-x**2))/(log(x) + 3)",
        "x*exp(-x)/(x + exp(2*x))",
        "(x + log(2/x))/(x + log(x) + 7)",
    ],
)
def test_dependent_logarithms_keep_their_branches(primitive):
    f = s.diff(s.sympify(primitive), x)
    result = s.integrate(f, x)
    assert not result.has(s.Integral)
    derivative = s.diff(result, x)
    for point in POINTS:
        assert relative_error(derivative, f, point) < 1e-20, point


@pytest.mark.parametrize("power", [-2, 2])
def test_no_answer_that_is_wrong_on_one_side_of_zero(power):
    f = x**power / s.sqrt(x**2 + s.sqrt(x**4 + 1))
    result = s.integrate(f, x)
    if not result.has(s.Integral):
        derivative = s.diff(result, x)
        for point in ["29/11", "-29/11", "1/3 + 2*I", "-1 - 3*I"]:
            assert relative_error(derivative, f, point) < 1e-10, point


@pytest.mark.parametrize(
    "integrand",
    ["1/(x*log(exp(x)))", "x/log(exp(2*x))**2", "sqrt(x**2 + sqrt(x**4 + 1))"],
)
def test_an_answer_for_the_real_line_needs_a_real_variable(integrand):
    # `log(exp(x))` is `x` only for an imaginary part of `x` up to pi.
    t = s.Symbol("t", real=True)
    f = s.sympify(integrand)
    result = s.integrate(f.subs(x, t), t)
    assert not result.has(s.Integral)
    derivative = s.diff(result.subs(t, x), x)
    for point in ["29/11", "1/3", "-3/7", "-29/11"]:
        assert relative_error(derivative, f, point) < 1e-10, point
    general = s.integrate(f, x)
    if not general.has(s.Integral):
        assert relative_error(s.diff(general, x), f, "3/2 + 7*I/2") < 1e-10


@pytest.mark.parametrize(
    "integrand",
    ["exp(-x)*sin(x)/x", "x**2/sqrt(x**2 + sqrt(x**4 + 1))", "log(x)*log(x**2)/x"],
)
def test_an_answer_for_positive_values_needs_a_positive_variable(integrand):
    p = s.Symbol("p", positive=True)
    f = s.sympify(integrand)
    result = s.integrate(f.subs(x, p), p)
    assert not result.has(s.Integral)
    derivative = s.diff(result.subs(p, x), x)
    for point in ["1/3", "29/11"]:
        assert relative_error(derivative, f, point) < 1e-10, point


def test_a_root_of_a_shifted_reciprocal_for_positive_parameters():
    # An answer with `sqrt(x)*sqrt(a*x + b)` has the wrong sign for negative `x`.
    a, b = s.symbols("a b", positive=True)
    f = s.sqrt(a + b / x)
    result = s.integrate(f, x)
    assert str(result) == "x*sqrt(a + b/x) + b*atanh(sqrt(a + b/x)/sqrt(a))/sqrt(a)"
    values = {a: R(3, 2), b: R(7, 5)}
    derivative = s.diff(result, x).subs(values)
    for point in ["3/10", "-3/10", "-7/10", "-21/10", "1 + I/2", "-2/5 + 9*I/10"]:
        assert relative_error(derivative, f.subs(values), point) < 1e-20, point
