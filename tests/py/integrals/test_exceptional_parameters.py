"""Definite integrals at parameter values where their general form fails."""

import pytest
import sympy_bela.sympy as s

x, u = s.symbols("x u")
a, b = s.symbols("a b", real=True)
R = s.Rational


def close(got, want):
    return abs(complex(s.N(got)) - complex(s.N(want))) < 1e-10


@pytest.mark.parametrize("parameter", [a, u])
def test_root_of_a_quadratic(parameter):
    value = s.integrate(s.sqrt(parameter + x**2), (x, 0, 1))
    assert value.subs(parameter, 0) == R(1, 2)
    points = [2, R(-1, 3), -2] + ([s.I, 1 - s.I] if parameter is u else [])
    for p in points:
        primitive = x * s.sqrt(p + x**2) / 2 + p * s.log(x + s.sqrt(p + x**2)) / 2
        want = primitive.subs(x, 1) - primitive.subs(x, 0)
        assert close(value.subs(parameter, p), want)


def test_gaussian_with_a_linear_term():
    p = s.Symbol("p", positive=True)
    value = s.integrate(s.exp(-p * x**2 + b * x), (x, -s.oo, s.oo))
    assert s.simplify(value.subs(b, 0) - s.sqrt(s.pi / p)) == 0
    assert close(value.subs({p: 2, b: 3}), s.sqrt(s.pi / 2) * s.exp(R(9, 8)))


def test_no_sector_contains_zero():
    value = s.integrate(s.exp(-(a**2) * x**2), (x, 0, s.oo))
    assert value.subs(a, 0).doit() == s.oo
    assert close(value.subs(a, 2), s.sqrt(s.pi) / 4)
    sector = s.Piecewise((1, abs(s.arg(u)) < 1), (2, True))
    assert [sector.subs(u, v) for v in (0, 1, -1)] == [2, 1, 2]


def test_a_factor_that_cancels_needs_no_case():
    # The densities of a normal variable whose mean is normal, too.
    m = s.Symbol("m", real=True)
    f = s.exp(-((x - 2) ** 2) / 32) * s.exp(-((m - x) ** 2) / 32) / (32 * s.pi)
    value = s.integrate(f, (x, -s.oo, s.oo))
    assert not value.has(s.Piecewise)
    want = s.exp(-((m - 2) ** 2) / 64) / (8 * s.sqrt(s.pi))
    assert all(close(value.subs(m, v), want.subs(m, v)) for v in (-1, 0, 2, 5))


@pytest.mark.parametrize("ends", [(0, 1), (0, 2), (-1, 0), (-1, 1)])
def test_infinite_at_a_single_value(ends):
    value = s.integrate(1 / s.sqrt(x**2 + a), (x, *ends))
    assert value.subs(a, 0) == s.oo
    for p in (R(1, 3), 2):
        lower, upper = (s.asinh(end / s.sqrt(p)) for end in ends)
        assert close(value.subs(a, p), upper - lower)


def test_power_of_a_factored_linear_function():
    k, z = s.symbols("k z")
    f = s.sqrt((z - 7) * (2 * x + k))
    value = s.integrate(s.Piecewise((f, x < 1), (0, True)), x)
    assert not value.has(s.Integral)
    left = value.subs(x, R(1, 2)) - value.subs(x, R(1, 4))
    assert left.subs(z, 7) == 0
    line = (2 * x + 3) ** R(3, 2) * s.sqrt(2) / 3
    want = line.subs(x, R(1, 2)) - line.subs(x, R(1, 4))
    assert close(left.subs({z: 9, k: 3}), want)
    assert value.subs(x, 1) == value.subs(x, 2)
