"""Random definite integrals against quadrature.

Each family has an antiderivative that can jump, or leave its region, between
the ends. The integrands come with the points at which quadrature must split.
An integral that stays unevaluated passes.
"""

import random

import mpmath
import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
t = s.Symbol("t", real=True)
R = s.Rational


def complex_number(rng):
    return s.Integer(rng.choice([-2, -1, 1, 2])) + s.I * R(
        rng.choice([-5, -2, 2, 4]), 3
    )


def step(rng):
    a = R(rng.randint(-5, 5), 2)
    g = rng.choice([s.S.One, x, s.cos(x), s.exp(x), 1 / (x**2 + 1)])
    return s.Heaviside(rng.choice([1, -1, 2]) * (x - a)) * g, [a]


def trigonometric(rng):
    b, c = rng.choice([(1, 0), (0, 1), (s.I, 1), (1 + s.I, 0)])
    return 1 / (complex_number(rng) + b * s.cos(x) + c * s.sin(x)), []


def exponential(rng):
    return 1 / (
        s.exp(rng.choice([1, 2, -1]) * x) + s.Integer(rng.choice([-2, 1, 2])) + s.I
    ), []


def rational(rng):
    return 1 / (x**2 + rng.choice([0, 1, s.I]) * x + complex_number(rng)), []


def binomial(rng):
    n, c = rng.choice([2, 3, 4]), rng.choice([1, 2, 3])
    p = R(rng.choice([-2, -1, 1, 2, 4]), 3)
    root = s.root(c, n)
    return x ** rng.choice([0, 1, 2]) * (x**n - c) ** p, [root, -root]


def logarithm(rng):
    c = rng.choice([s.I, 1 + s.I, -1 + s.I])
    z = complex_number(rng)
    crossing = -s.im(z) / s.im(c)
    return rng.choice([1, x]) * s.log(c * x + z), [crossing]


FAMILIES = [step, trigonometric, exponential, rational, binomial, logarithm]


@pytest.mark.parametrize("family", FAMILIES, ids=lambda f: f.__name__)
def test_matches_quadrature(family):
    rng = random.Random(family.__name__)
    for _ in range(6):
        f, splits = family(rng)
        a, b = sorted(R(k, 3) for k in rng.sample(range(-9, 13), 2))
        got = s.integrate(f, (x, a, b))
        if got.has(s.Integral):
            continue
        g = s.lambdify(t, f.subs(x, t), "mpmath")
        points = [a, *sorted(p for p in splits if a < p < b), b]
        with mpmath.workdps(20):
            knots = [mpmath.mpf(str(p.evalf(25))) for p in points]
            want, error = mpmath.quad(g, knots, error=True)
        if error > 1e-8:  # a pole: no finite value
            assert got.has(s.nan, s.oo, s.zoo), (f, a, b, got)
            continue
        value = mpmath.mpmathify(got.evalf(20))
        assert mpmath.almosteq(value, want, 1e-7, 1e-7), (f, a, b, got)


a = s.Symbol("a")
ROOT = 1 / s.sqrt(1 + 1 / x**2) / (1 + x**2)


@pytest.mark.parametrize(
    "f, low, high, value",
    [
        ((x**a - 1) / s.log(x), 0, 1, s.log(a + 1)),
        (x ** R(1, 3) * s.exp(x), -3, -1, 0.18738829599 + 0.3245660494j),
        (s.log(x) * s.exp(-x), -1, 1, -2.11450175075 + 5.39814156908j),
        (ROOT.diff(x), -1, s.oo, -s.sqrt(2) / 4),
        (ROOT.diff(x), s.oo, -1, s.sqrt(2) / 4),
    ],
)
def test_value_from_the_branch_of_the_integrand(f, low, high, value):
    got = s.integrate(f, (x, low, high)).subs(a, R(3, 2))
    assert abs(complex(s.N(got - s.sympify(value).subs(a, R(3, 2))))) < 1e-9


def test_value_without_its_conditions_is_kept():
    f = s.exp(a * (x**3 - 3 * x))
    assert not s.integrate(f, (x, 0, s.oo), conds="none").has(s.Integral)
