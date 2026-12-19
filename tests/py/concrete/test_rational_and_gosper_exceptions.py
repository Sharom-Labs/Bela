"""Sums of rational functions, and Gosper sums at small limits."""

import random

import sympy_bela.sympy as s
import mpmath
import pytest

k = s.Symbol("k", integer=True)
n = s.Symbol("n", integer=True, nonnegative=True)
R = s.Rational


def test_rational_poles():
    rng = random.Random(499)
    for _ in range(8):
        (p, q), (u, v) = ((rng.randint(1, 4), rng.randint(0, 5)) for _ in range(2))
        f = 1 / ((p * k + q) * (u * k + v))
        got = s.summation(f, (k, 1, s.oo))
        assert not got.has(s.nan, s.zoo, s.oo)
        if not got.has(s.Sum):
            want = mpmath.nsum(
                lambda t, p=p, q=q, u=u, v=v: 1 / ((p * t + q) * (u * t + v)),
                [1, mpmath.inf],
            )
            assert mpmath.almosteq(mpmath.mpmathify(got.evalf(20)), want, 1e-10)


def test_known_value():
    assert (
        s.simplify(s.summation(1 / (k * (2 * k + 1)), (k, 1, s.oo)) - 2 + 2 * s.log(2))
        == 0
    )


def test_symbolic_poles_give_nothing_infinite():
    a, b = s.symbols("a b")
    m = s.Symbol("m", integer=True)
    for f, hi in (
        (1 / ((k + a) * (k + 3)), s.oo),
        (1 / (k**2 - a**2), s.oo),
        (1 / (a * k + b), m),
    ):
        got = s.summation(f, (k, 1, hi))
        assert not got.has(s.nan, s.zoo)
        if hi is s.oo:
            value = got.subs(a, R(1, 3)).doit()
            assert value.has(s.Sum) or value.evalf().is_finite


@pytest.mark.parametrize(("coefficient", "expected"), [(5, R(1, 10)), (-5, -R(1, 35))])
def test_simplify_specialized_rational_telescoper(coefficient, expected):
    c = s.Symbol("c", nonzero=True)
    term = 1 / ((c * k + 2) * (c * k + 7))
    held = s.Sum(term.subs(c, coefficient), (k, 0, s.oo))
    assert held.simplify(doit=False).has(s.Sum)
    assert s.summation(term, (k, 0, s.oo)).subs(c, coefficient).simplify() == expected


def test_simplify_rational_telescoper_preserves_interior_pole():
    tail = s.Sum(1 / ((k - 2) * (k - 1)), (k, 0, s.oo))
    assert tail.simplify().has(s.Sum)


@pytest.mark.parametrize(
    "f",
    [
        (-1) ** k * s.binomial(n, k),
        k * (-1) ** k * s.binomial(n, k),
        k**2 * (-1) ** k * s.binomial(n, k),
        k * s.factorial(k),
    ],
)
def test_gosper_at_small_limits(f):
    got = s.summation(f, (k, 0, n))
    for size in range(7):
        terms = sum(f.subs({n: size, k: j}) for j in range(size + 1))
        assert s.simplify(got.subs(n, size).doit() - terms) == 0
