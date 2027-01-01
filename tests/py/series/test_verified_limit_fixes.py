"""Verified SymPy 1.14 limit bugs that bela fixes (docs/known-differences-index.md,
bugs 25 and 26).

Each corrected value is checked against high-precision numerics of the
expression near the limit point.
"""

import mpmath
import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a")


# Bug 25: li(x) ~ x/log(x)*(1 + 1/log(x) + 2/log(x)**2 + ...) as x -> oo.
LI_LIMITS = [
    ("log(x)*(log(x)*li(x)/x - 1)", 1),
    ("log(x)*li(x)/x - 1", 0),
    ("log(x)**2*(log(x)*li(x)/x - 1 - 1/log(x))", 2),
    ("li(x)*log(x)**2/x - log(x)", 1),
    ("li(x)*log(x)/x", 1),
]


@pytest.mark.parametrize("expr, value", LI_LIMITS)
def test_li_limits_at_infinity(expr, value):
    assert s.limit(s.sympify(expr), x, s.oo) == value


def test_li_series_at_regular_point():
    # li is analytic at 2: its Taylor series, not a truncated log-sum.
    ser = s.series(s.li(2 + x), x, 0, 3).removeO()
    expected = s.li(2) + x / s.log(2) - x**2 / (4 * s.log(2) ** 2)
    assert s.simplify(ser - expected) == 0


@pytest.mark.parametrize("n", [2, 3])
def test_li_series_at_zero_retains_a_real_small_value(n):
    series = s.li(x).series(x, 0, n)
    point = s.Rational(1, 1000)
    value = complex(series.removeO().subs(x, point).evalf(30))
    with mpmath.workdps(30):
        expected = complex(mpmath.li(mpmath.mpf("0.001")))
    assert abs(value - expected) < float(point**n)


# Bug 26: a**a written as exp(a*log(a)) in one series and a**a in another.
def test_power_tower_quotient_limit():
    e = (x**a - a**x) / (x**x - a**a)
    expected = (1 - s.log(a)) / (1 + s.log(a))
    symbolic = s.limit(e, x, a)
    assert symbolic.subs(a, 0) == -s.oo
    assert s.limit(e, x, a, dir="-").subs(a, 0) is s.nan
    for av in [2, 3, s.Rational(1, 2), s.Rational(7, 3)]:
        got = s.limit(e.subs(a, av), x, av)
        assert s.simplify(got - expected.subs(a, av)) == 0
        assert s.simplify(symbolic.subs(a, av) - got) == 0
    assert (
        s.simplify(s.limit((x**a - a**x) / (x - a), x, a) - (a**a * (1 - s.log(a))))
        == 0
    )
    assert (
        s.simplify(s.limit((x**x - a**a) / (x - a), x, a) - (a**a * (1 + s.log(a))))
        == 0
    )


@pytest.mark.parametrize(
    ("direction", "expected"), [("+", s.oo), ("-", -s.oo), ("+-", s.zoo)]
)
def test_power_tower_quotient_at_stationary_center(direction, expected):
    expr = (x**a - a**x) / (x**x - a**a)
    center = s.exp(-1)
    assert s.limit(expr, x, a, dir=direction).subs(a, center) == expected
    assert s.limit(expr.subs(a, center), x, center, dir=direction) == expected


def test_li_series_at_one():
    # li(z) = Ei(log(z)) with log(z) -> 0: a series in x with its order term,
    # not SymPy's truncated sum of powers of log(1 + x).
    ser = s.li(1 + x).series(x, 0, 4)
    assert str(ser) == "EulerGamma + log(x) + x/2 - x**2/24 + x**3/72 + O(x**4)"
    with mpmath.workdps(30):
        for xv in ["1e-3", "1e-3j", "-1e-3j"]:
            h = mpmath.mpmathify(xv)
            approx = complex(
                ser.removeO().evalf(30, subs={x: s.sympify(xv.replace("j", "*I"))})
            )
            assert abs(approx - complex(mpmath.li(1 + h))) < 1e-11
        # From below li is real (SymPy's log(log(1 + x)) carries I*pi there).
        below = s.li(1 + x).series(x, 0, 3, dir="-")
        assert str(below) == "EulerGamma + log(-x) + x/2 - x**2/24 + O(x**3)"
        approx = complex(below.removeO().subs(x, s.Rational(-1, 1000)).evalf(30))
        assert abs(approx - complex(mpmath.li(mpmath.mpf("0.999")))) < 1e-8


def test_log_of_positive_sum_does_not_guess_the_dominating_power():
    n, a, b = s.symbols("n a b", positive=True)
    result = s.limit(s.log(n**a + 3 * n**b) / s.log(n), n, s.oo)
    for first, second in ((2, 3), (3, 2), (2, 2)):
        assert result.subs({a: first, b: second}) == max(first, second)


@pytest.mark.parametrize("function,scale", [(s.Ci, 1), (s.Chi, 2)])
def test_trigonometric_integral_has_the_same_log_germ_on_either_side(function, scale):
    # After subtracting log, the analytic remainder has value EulerGamma.
    arg = -scale * x
    for side in ("-", "+"):
        assert s.limit(function(arg) - s.log(arg), x, 0, dir=side) == s.EulerGamma
