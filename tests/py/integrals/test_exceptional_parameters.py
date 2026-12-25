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


p = s.Symbol("p", real=True)


@pytest.mark.parametrize(
    "f, lower, upper, primitive",
    [
        (1 / (x**2 + a), 0, p, lambda z, r: s.atan(z / s.sqrt(r)) / s.sqrt(r)),
        (1 / s.sqrt(x**2 + a), -p, p, lambda z, r: s.asinh(z / s.sqrt(r))),
        (1 / s.sqrt(x**2 + a), 0, p, lambda z, r: s.asinh(z / s.sqrt(r))),
        (1 / (x - a), 0, 1, lambda z, r: s.log(abs(z - r))),
        (1 / (x - a), -p, p, lambda z, r: s.log(abs(z - r))),
        (x / (x**2 + a), 0, p, lambda z, r: s.log(abs(z**2 + r)) / 2),
        (1 / (a * x + 1), 0, p, lambda z, r: s.log(abs(r * z + 1)) / r if r else z),
    ],
)
def test_parameter_in_the_integrand_and_a_limit(f, lower, upper, primitive):
    value = s.integrate(f, (x, lower, upper))
    numbers = [-3, -1, R(-1, 3), 0, R(1, 2), 1, 2]
    for r in numbers:
        for w in numbers if upper == p else [1]:
            lo, hi = sorted([s.sympify(lower).subs(p, w), s.sympify(upper).subs(p, w)])
            if lo == hi:
                continue
            got = value.subs({a: r, p: w})
            zeros = s.solveset(s.denom(f).subs(a, r), x, s.S.Reals)
            if any(lo <= zero <= hi for zero in zeros):
                # Only 1/sqrt has a finite integral up to a simple zero.
                if r == 0 or f.as_base_exp()[1] != -R(1, 2):
                    assert got.has(s.Integral, s.oo, -s.oo, s.zoo, s.nan)
                continue
            assert not got.has(s.Integral), (r, w)
            ends = [s.sympify(e).subs(p, w) for e in (lower, upper)]
            want = primitive(ends[1], r) - primitive(ends[0], r)
            assert close(got, want), (r, w)


def test_a_condition_implied_by_another_is_left_out():
    value = s.integrate(x / (x**2 - 9), (x, a, a + 1))
    assert value.args[0][1].count(s.core.relational.Relational) == 4


def moment_of_a_logarithm(power, c, end):
    """`y**power*log(y + c)` integrated from `-c`, up to a constant."""
    n, z = power + 1, s.Symbol("z")
    product = z**n - (-c) ** n
    rest = s.Poly(product, z).quo(s.Poly(z + c, z)).integrate().as_expr()
    singular = 0 if end == -c else product.subs(z, end) * s.log(end + c)
    return (singular - rest.subs(z, end)) / n


@pytest.mark.parametrize("real", [True, None])
@pytest.mark.parametrize("power", [0, 1, 2])
@pytest.mark.parametrize("at_the_lower_end", [False, True])
def test_logarithm_that_vanishes_at_a_limit(real, power, at_the_lower_end):
    y, q, r = s.symbols("y q r", real=real)
    ends = (q, 1) if at_the_lower_end else (0, q)
    value = s.integrate(y**power * s.log(r + y), (y, *ends))
    for c in (s.S(-2), R(-1, 2), s.S(0), s.S(1), s.S(3)):
        for w in (-c, -c + R(1, 4), -c - 2):
            lower, upper = (s.sympify(e).subs(q, w) for e in ends)
            want = moment_of_a_logarithm(power, c, upper) - moment_of_a_logarithm(
                power, c, lower
            )
            assert close(value.subs({q: w, r: c}), want), (c, w)


def test_logarithm_that_vanishes_at_a_number():
    value = s.integrate(s.log(x - 2), (x, 0, a))
    for w in (2, 1, 4):
        want = moment_of_a_logarithm(0, s.S(-2), s.S(w)) - moment_of_a_logarithm(
            0, s.S(-2), s.S(0)
        )
        assert close(value.subs(a, w), want)
    assert not s.integrate(s.log(x), (x, 1, a)).has(s.Piecewise)


@pytest.mark.parametrize("slope", [0, 2, 1 + s.I])
def test_indefinite_affine_exponential_with_float_coefficient(slope):
    t, y, z = s.symbols("t y z")
    f = s.exp(-2 * s.I * s.pi * (z * x + t * y) / (500 * 10**-9))
    value = s.integrate(f, z)
    point = {x: slope, z: R(1, 10**6), t: R(3, 10**7), y: R(4, 7)}
    assert not value.subs(point, simultaneous=True).has(s.Integral)
    got = complex(s.N(value.diff(z).subs(point, simultaneous=True)))
    want = complex(s.N(f.subs(point, simultaneous=True)))
    # With a complex slope the exponential's magnitude need not be one.
    assert got == pytest.approx(want, rel=1e-13)
