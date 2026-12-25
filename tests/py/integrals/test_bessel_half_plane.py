"""Antiderivatives of a power times a Bessel function hold in the whole plane."""

import pytest
import sympy_bela.sympy as s

x, a = s.symbols("x a")
n = s.Symbol("n", integer=True)
R = s.Rational
K, Y, J, I = s.besselk, s.bessely, s.besselj, s.besseli
SCALE = R(4, 5) - s.I / 3
POINTS = [1.2, -1.2, 1 + 0.5j, 1 - 0.5j, -1 + 0.5j, -1 - 0.5j]


def check(f, primitive, parameters=()):
    assert not primitive.has(s.Integral, s.meijerg)
    slope = s.lambdify(x, (primitive.diff(x) - f).subs(parameters), "mpmath")
    assert all(abs(slope(v)) < 1e-10 for v in POINTS)


@pytest.mark.parametrize("function", [K, Y])
@pytest.mark.parametrize(
    ("power", "order"),
    [
        (0, 0),
        (1, 0),
        (2, 0),
        (5, 0),
        (0, 1),
        (1, 1),
        (6, 1),
        (3, 4),
        (-2, 0),
        (0, R(1, 3)),
    ],
)
def test_power_times_second_solution(function, power, order):
    f = x**power * function(order, x)
    check(f, s.integrate(f, x))


@pytest.mark.parametrize(
    "f",
    [
        K(0, a * x),
        x * Y(1, a * x),
        x**4 * K(1, a * x),
        x * K(0, a * x**2),
        K(0, x**2),
        K(0, a / x),
        (x + 1) * K(0, 2 * x + a),
        s.hankel1(0, a * x),
        x**2 * s.hankel2(2, a * x),
    ],
)
def test_other_arguments(f):
    check(f, s.integrate(f, x), {a: SCALE})


def test_chosen_method():
    f = x * K(1, x)
    check(f, s.integrate(f, x, meijerg=True))


def test_symbolic_integer_order():
    f = x**n * K(n, x)
    check(f, s.integrate(f, x), {n: 2})


def test_logarithmic_case_stays_open():
    assert s.integrate(K(0, x) / x, x).has(s.Integral)


def test_interval_with_the_branch_point():
    value = s.integrate(K(0, x), (x, -1, 1))
    half = s.integrate(K(0, x), (x, 0, 1))
    other = s.integrate(I(0, x), (x, 0, 1))
    error = s.lambdify((), value - 2 * half + s.I * s.pi * other, "mpmath")
    assert abs(error()) < 1e-10


def test_nonnegative_argument_keeps_the_closed_form():
    p = s.Symbol("p", positive=True)
    assert not s.integrate(p**2 * K(0, p), p).has(s.Integral)
