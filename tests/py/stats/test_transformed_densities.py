"""The density of a function of a random variable: over the support, with
every branch of the inverse, and zero elsewhere."""

import math
from itertools import pairwise

import pytest
from sympy_bela.sympy import (
    Integral,
    Rational,
    S,
    erf,
    erfinv,
    exp,
    log,
    oo,
    pi,
    sqrt,
    symbols,
)
from sympy_bela.sympy.stats import (
    Exponential,
    Gamma,
    Normal,
    P,
    Pareto,
    Uniform,
    cdf,
    density,
)

t = symbols("t", real=True)
X = Normal("X", 0, 1)
Y = Exponential("Y", 2)
U = Uniform("U", 0, 1)
W = Uniform("W", -1, 2)
G = Gamma("G", 2, 3)
R = Pareto("R", 1, Rational(3, 2))
Z = Normal("Z", 1, 2)


@pytest.mark.parametrize(
    "variable, at, expected",
    [
        (Y**2, 1, exp(-2)),
        (Y**2, -1, 0),
        (G**2, 1, exp(-Rational(1, 3)) / 18),
        (R**2, 4, Rational(3, 2) * S(2) ** Rational(-5, 2) / 4),
        (R**2, Rational(1, 2), 0),
        (X**2, -1, 0),
        (X**2, 1, exp(-S.Half) / sqrt(2 * pi)),
        (exp(X), -1, 0),
        (exp(X), 1, 1 / sqrt(2 * pi)),
        (U**2, -S.Half, 0),
        (U**2, Rational(1, 4), 1),
        (W**2, Rational(1, 4), Rational(2, 3)),
        (W**2, Rational(9, 4), Rational(1, 9)),
        (X + Z, 1, 1 / sqrt(10 * pi)),
    ],
    ids=str,
)
def test_density_at(variable, at, expected):
    assert (density(variable)(at) - expected).simplify() == 0


@pytest.mark.parametrize(
    "variable, at, expected",
    [
        (Y**2, 1, 1 - exp(-2)),
        (X**2, 1, erf(sqrt(2) / 2)),
        (X**2, -1, 0),
        (exp(X), 1, S.Half),
        (1 / U, 2, S.Half),
        (W**2, Rational(1, 4), Rational(1, 3)),
        (W**2, Rational(9, 4), Rational(5, 6)),
        (W**2, 4, 1),
        (W**3 - W, 0, Rational(1, 3)),
    ],
    ids=str,
)
def test_cdf_at(variable, at, expected):
    assert abs((cdf(variable)(at) - expected).evalf()) < 1e-12


@pytest.mark.parametrize(
    "variable",
    [
        Y**2,
        2 * Y + 1,
        U**2,
        1 / U,
        W**2,
        W**3 - W,
        U - U**2,
        log(U),
        -Y,
        X**3,
        X**3 - X,
        1 / Y,
    ],
    ids=str,
)
def test_density_agrees_with_the_distribution(variable):
    """P(h(X) <= t) by counting over quantiles of X."""
    source = next(iter(variable.free_symbols))
    count = 400
    inverse = {
        U: lambda p: p,
        W: lambda p: 3 * p - 1,
        Y: lambda p: -log(1 - p) / 2,
        X: lambda p: sqrt(2) * erfinv(2 * p - 1),
    }[source]
    values = sorted(
        float(variable.subs(source, inverse(Rational(2 * k + 1, 2 * count))).evalf())
        for k in range(count)
    )
    f = density(variable)
    low, high = values[count // 5], values[4 * count // 5]
    # Split at known critical values before quadrature. A cubic change of
    # variable at both ends regularizes inverse square or cube roots.
    if variable in (W**3 - W, X**3 - X):
        turns = (-2 * math.sqrt(3) / 9, 2 * math.sqrt(3) / 9)
    elif variable == X**3:
        turns = (0.0,)
    else:
        turns = ()
    knots = [low, *(t for t in turns if low < t < high), high]
    steps = 200
    total = 0.0
    for left, right in pairwise(knots):
        width = right - left
        for k in range(steps):
            u = (k + 0.5) / steps
            if turns:
                scale = u**3 + (1 - u) ** 3
                point = left + width * u**3 / scale
                jacobian = width * 3 * (u * (1 - u) / scale) ** 2
            else:
                point, jacobian = left + width * u, width
            total += float(f(point)) * jacobian / steps
    assert abs(total - 0.6) < 0.03


def test_density_can_be_evaluated_off_symbolic_support():
    end = symbols("end", positive=True)
    variable = Uniform("variable", 0, end)
    f = density(variable**2)
    assert f(-1) == 0
    assert f(1).subs(end, 2) == Rational(1, 4)


def test_probability_of_a_sum_of_normals():
    assert (P(X + Z > 1) - S.Half).simplify() == 0
    assert density(X + Z)(t).subs(t, oo) == 0


def test_normal_sum_density_can_be_held_as_an_integral():
    assert isinstance(density(X + Z, evaluate=False)(t), Integral)
