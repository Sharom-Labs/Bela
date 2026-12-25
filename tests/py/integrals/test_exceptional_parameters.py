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


def test_no_value_past_a_pole_inside():
    c, w = s.symbols("c w")
    value = s.integrate((x**2 + c) ** R(-3, 2), (x, -w / 2, w / 2))
    assert value == w / (c * s.sqrt(c + w**2 / 4))


def test_factor_that_cancels_needs_no_case():
    f = s.exp(-((u - x) ** 2) / 32) * s.exp(-((x - 1) ** 2) / 8)
    value = s.integrate(f, (x, -s.oo, s.oo))
    assert not value.has(s.Piecewise)
    for at in (1, 3):
        want = 4 * s.sqrt(s.pi * R(2, 5)) * s.exp(-R((at - 1) ** 2, 40))
        assert close(value.subs(u, at), want)
