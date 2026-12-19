"""Differentiating a remainder loses one order per expansion-variable derivative."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("degree", [2, 3, 4])
@pytest.mark.parametrize("count", [1, 2, 3, 4])
@pytest.mark.parametrize("rate", [s.Rational(2, 3), -2, s.I])
def test_exponential_derivative_has_every_requested_coefficient(degree, count, rate):
    x = s.Symbol("x")
    actual = s.Derivative(s.exp(rate * x), (x, count)).series(x, n=degree).doit()
    # Independent exact Taylor coefficients: (d/dx)^k exp(a*x) = a^k exp(a*x).
    expected = sum(rate ** (j + count) * x**j / s.factorial(j) for j in range(degree))
    assert actual == expected + s.O(x**degree)


@pytest.mark.parametrize("count", [1, 2, 3, 4])
@pytest.mark.parametrize("function,offset", [(s.sin, 0), (s.cos, 1)])
def test_trigonometric_derivative_coefficients(count, function, offset):
    x = s.Symbol("x")
    values = (0, 1, 0, -1)
    expected = sum(
        values[(j + count + offset) % 4] * x**j / s.factorial(j) for j in range(5)
    )
    actual = s.Derivative(function(x), (x, count)).series(x, n=5).doit()
    assert actual == expected + s.O(x**5)


@pytest.mark.parametrize("x_count", [0, 1, 2, 3])
@pytest.mark.parametrize("y_count", [1, 2])
def test_only_expansion_variable_derivatives_reduce_remainder_order(x_count, y_count):
    x, y = s.symbols("x y")
    original = s.Derivative(s.exp(2 * x + 3 * y), (x, x_count), (y, y_count))
    actual = original.series(x, n=3).doit()
    expected = 2**x_count * 3**y_count * s.exp(3 * y) * (1 + 2 * x + 2 * x**2)
    assert (actual.removeO() - expected).expand() == 0
    assert actual.getO() == s.O(x**3)


@pytest.mark.parametrize("count", [1, 2, 3, 4])
def test_nseries_reports_actual_differentiated_remainder_order(count):
    x = s.Symbol("x")
    actual = s.Derivative(s.exp(x), (x, count)).nseries(x, n=6).doit()
    expected = sum(x**j / s.factorial(j) for j in range(6 - count))
    assert actual == expected + s.O(x ** (6 - count))


@pytest.mark.parametrize("count", [1, 2, 3])
def test_exact_polynomial_derivatives_do_not_acquire_a_remainder(count):
    x = s.Symbol("x")
    actual = s.Derivative(x**5, (x, count)).series(x, n=7).doit()
    assert actual == s.factorial(5) / s.factorial(5 - count) * x ** (5 - count)


@pytest.mark.parametrize("count", [1, 2, 3])
def test_laurent_derivative_keeps_pole_and_regular_coefficients(count):
    x = s.Symbol("x")
    actual = s.Derivative(s.exp(x) / x, (x, count)).series(x, n=3).doit()
    expected = (-1) ** count * s.factorial(count) / x ** (count + 1)
    expected += sum(x**j / (s.factorial(j) * (j + count + 1)) for j in range(3))
    assert actual == expected + s.O(x**3)


@pytest.mark.parametrize("point", [-2, 1])
@pytest.mark.parametrize("count", [1, 2, 3])
def test_shifted_derivative_series(point, count):
    x = s.Symbol("x")
    actual = s.Derivative(s.exp(x), (x, count)).series(x, point, n=3).doit()
    expected = s.exp(point) * sum((x - point) ** j / s.factorial(j) for j in range(3))
    assert (actual.removeO() - expected).expand() == 0
    assert actual.getO() == s.O((x - point) ** 3, (x, point))


@pytest.mark.parametrize("direction", ["+", "-"])
@pytest.mark.parametrize("count", [1, 2, 3])
def test_affine_direction_chain_factor(direction, count):
    x = s.Symbol("x")
    actual = (
        s.Derivative(s.exp(2 * x), (x, count)).series(x, 1, n=3, dir=direction).doit()
    )
    expected = 2**count * s.exp(2) * (1 + 2 * (x - 1) + 2 * (x - 1) ** 2)
    assert (actual.removeO() - expected).expand() == 0
    assert actual.getO() == s.O((x - 1) ** 3, (x, 1))


@pytest.mark.parametrize("direction", [s.I, -s.I])
@pytest.mark.parametrize("count", [1, 2, 3])
def test_complex_direction_chain_factor(direction, count):
    x = s.Symbol("x")
    actual = (
        s.Derivative(s.exp(2 * x), (x, count)).series(x, n=3, cdir=direction).doit()
    )
    assert actual == 2**count * (1 + 2 * x + 2 * x**2) + s.O(x**3)


def test_held_zero_derivative_shape_remains_114_compatible():
    x = s.Symbol("x")
    actual = s.Derivative(s.exp(x), x).series(n=3)
    assert s.Derivative(1, x) in actual.args
    assert actual.doit() == 1 + x + x**2 / 2 + s.O(x**3)
    assert next(s.Derivative(s.cos(x), x).lseries()) == s.Derivative(1, x)
