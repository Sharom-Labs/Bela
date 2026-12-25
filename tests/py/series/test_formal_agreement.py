"""Formal power series agree with the Taylor coefficients of the function."""

import pytest
import sympy_bela.sympy as s

x, a, b = s.symbols("x a b")
R = s.Rational
FormalPowerSeries = type(s.fps(s.exp(x), x))


def coefficients(series, count):
    p = s.expand(series.truncate(count).removeO())
    return [p.coeff(x, i) for i in range(count)]


def reciprocal(denominator, count):
    """The coefficients of 1/denominator by long division."""
    d = [s.Poly(denominator, x).coeff_monomial(x**i) for i in range(count)]
    out = []
    for i in range(count):
        known = sum((d[j] * out[i - j] for j in range(1, i + 1)), s.Integer(0))
        out.append((int(i == 0) - known) / d[0])
    return out


@pytest.mark.parametrize(
    "denominator",
    [
        1 - x - x**2,
        1 + x + x**2,
        2 + x + x**2,
        1 - x - x**3,
        s.expand((1 - x - x**2) ** 2),
        1 - 1000 * x,
        1 - x**2,
        (1 - x) ** 3,
    ],
)
def test_reciprocal_polynomial(denominator):
    series = s.fps(1 / denominator, x)
    if isinstance(series, FormalPowerSeries):
        got = coefficients(series, 8)
        want = reciprocal(s.expand(denominator), 8)
        assert all(abs((g - w).n()) < 1e-9 for g, w in zip(got, want))


def test_reciprocal_quadratics_have_a_series():
    for denominator in (1 - x - x**2, 1 + x + x**2):
        assert isinstance(s.fps(1 / denominator, x), FormalPowerSeries)


@pytest.mark.parametrize(
    "f, taylor",
    [
        (s.cos(x) ** 3, [1, 0, -R(3, 2), 0, R(7, 8), 0]),
        (s.sin(x) ** 3, [0, 0, 0, 1, 0, -R(1, 2)]),
        (s.sinh(x) ** 3, [0, 0, 0, 1, 0, R(1, 2)]),
    ],
)
def test_no_undetermined_constant_is_left(f, taylor):
    series = s.fps(f, x)
    assert isinstance(series, FormalPowerSeries)
    assert [s.simplify(c) for c in coefficients(series, 6)] == taylor


@pytest.mark.parametrize("f", [s.exp(-1 / x**2), s.exp(-1 / x)])
def test_flat_function_is_not_zero(f):
    assert s.fps(f, x) == f
    mixed = s.fps(f + s.cos(x), x)
    assert mixed.polynomial(4) == f + 1 - x**2 / 2


def test_sum_keeps_the_factor_of_each_term():
    series = s.fps(a * s.exp(x) + b * s.sin(x), x)
    assert [s.expand(c) for c in coefficients(series, 6)] == [
        a,
        a + b,
        a / 2,
        a / 6 - b / 6,
        a / 24,
        a / 120 + b / 120,
    ]


@pytest.mark.parametrize("swap", [False, True])
def test_sum_of_shifted_symbolic_powers(swap):
    n = s.Symbol("n")
    terms = [x ** (n - 2) * s.sin(x), x**n * s.exp(x)]
    parts = [s.fps(t, x).polynomial(9) for t in terms]
    total = s.fps(s.Add(*terms[:: -1 if swap else 1]), x)
    got = s.expand(s.powsimp(s.expand(total.polynomial(6) / x**n)))
    want = s.expand(s.powsimp(s.expand(sum(parts) / x**n)))
    for i in range(-2, 5):
        assert got.coeff(x, i) == want.coeff(x, i)
    assert got.coeff(x, 1) == R(5, 6)


def test_function_smaller_than_every_power_at_infinity():
    assert s.fps(s.exp(x), x, -s.oo).truncate(4) == s.O(1 / x**4, (x, s.oo))


@pytest.mark.parametrize(
    "f",
    [
        1 / (x**2 + 2 * x + 5) ** 2,
        1 / (1 - x - x**3),
        1 / (1 - x - x**3) ** 2,
        (x + 2) / (x**2 - 3 * x + 3) ** 3,
        x**5 / (1 - x - x**2),
        1 / ((1 - x) * (1 + x**2)),
        (1 + x) / (4 + x**2) ** 2,
        (2 * x + 1) / (x**2 - 2),
        1 / (s.sqrt(2) + s.pi * x + x**2),
        1 / (x**2 - 2 * a * x + b),
        (a + x) / (x**2 + b) ** 2,
        1 / (a + b * x),
    ],
)
def test_rational_functions_have_a_series(f):
    series = s.fps(f, x)
    assert isinstance(series, FormalPowerSeries)
    point = {a: R(3, 7), b: R(5, 3)}
    taylor = s.series(f.subs(point), x, 0, 7).removeO()
    got = series.truncate(7).removeO().subs(point)
    for i in range(7):
        difference = got.expand().coeff(x, i) - taylor.expand().coeff(x, i)
        assert abs(complex(difference.n())) < 1e-9


def test_series_holds_for_a_double_root():
    series = s.fps(1 / (x**2 - 2 * x + a), x)
    got = coefficients(series, 5)
    assert [s.simplify(c.subs(a, 1)) for c in got] == [1, 2, 3, 4, 5]


def test_rational_function_with_a_pole_at_zero():
    series = s.fps(1 / (x * (1 - x - x**2)), x)
    want = 1 / x + 1 + 2 * x + 3 * x**2 + 5 * x**3
    assert s.expand(series.truncate(4).removeO() - want) == 0


def test_roots_without_a_closed_form():
    f = 1 / (x**5 - x - 1)
    assert s.fps(f, x) == f
