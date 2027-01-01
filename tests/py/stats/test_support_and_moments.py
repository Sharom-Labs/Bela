"""Moments, distribution functions off the support, and the largest and
smallest of independent variables, against values derived by hand."""

import pytest
from sympy_bela.sympy import (
    Max,
    Min,
    Rational,
    S,
    exp,
    expint,
    oo,
    pi,
    simplify,
    sqrt,
)
from sympy_bela.sympy.stats import (
    Bernoulli,
    BoundedPareto,
    E,
    Exponential,
    GammaInverse,
    GaussianInverse,
    Geometric,
    Gompertz,
    Kumaraswamy,
    Levy,
    LogCauchy,
    LogitNormal,
    LogLogistic,
    LogNormal,
    Maxwell,
    P,
    Poisson,
    PowerFunction,
    QuadraticU,
    Triangular,
    Uniform,
    WignerSemicircle,
    Zeta,
    cdf,
    density,
    entropy,
    variance,
)

HALF = Rational(1, 2)


def test_probability_of_the_largest_and_smallest():
    a, b = Uniform("A", 0, 1), Uniform("B", 0, 1)
    # Both are below 1/2 with probability 1/2 * 1/2.
    assert P(Max(a, b) < HALF) == Rational(1, 4)
    assert P(Max(a, b) > HALF) == Rational(3, 4)
    assert P(Min(a, b) < Rational(1, 3)) == Rational(5, 9)
    assert P(Min(a, b) > Rational(1, 3)) == Rational(4, 9)
    assert P(Rational(1, 3) < Min(a, b)) == Rational(4, 9)


def test_density_of_the_largest_and_smallest():
    a, b = Uniform("A", 0, 1), Uniform("B", 0, 1)
    largest, smallest = density(Max(a, b)), density(Min(a, b))
    for z in (Rational(1, 4), Rational(2, 3)):
        assert largest(z) == 2 * z
        assert smallest(z) == 2 - 2 * z
    assert largest(2) == smallest(2) == largest(-1) == smallest(-1) == 0
    # The smallest of two exponential variables has the sum of the rates.
    x, y = Exponential("X", 2), Exponential("Y", 3)
    assert simplify(density(Min(x, y))(1) - 5 * exp(-5)) == 0
    assert density(Min(x, y))(-1) == 0


def test_density_with_an_extremum_inside_is_refused():
    a, b, c = (Uniform(n, 0, 1) for n in "ABC")
    with pytest.raises(NotImplementedError):
        density(Max(a, b) + c)


def test_log_logistic_moments():
    # E(X**k) = (k*pi/beta)/sin(k*pi/beta) for k < beta and alpha = 1
    x = LogLogistic("O", 1, 3)
    mean = 2 * sqrt(3) * pi / 9
    second = 4 * sqrt(3) * pi / 9
    assert simplify(E(x) - mean) == 0
    assert simplify(E(x**2) - second) == 0
    assert simplify(variance(x) - second + mean**2) == 0
    assert E(x**3) == oo
    assert E(LogLogistic("O", 1, 1)) == oo


def test_quadratic_u_moments():
    # The density on [0, 2] is 3*(x - 1)**2/2.
    assert variance(QuadraticU("Q", 0, 2)) == Rational(3, 5)
    assert E(QuadraticU("Q", 1, 5)) == 3


def test_gompertz_mean():
    assert abs(E(Gompertz("G", 1, 1)).n() - (exp(1) * expint(1, 1)).n()) < 1e-12


def test_kumaraswamy_support():
    x = Kumaraswamy("K", 2, 3)
    # 3*B(3/2, 3)
    assert E(x) == Rational(16, 35)
    assert density(x)(2) == 0


@pytest.mark.parametrize(("peak", "mean"), [(0, 1), (3, 2), (1, Rational(4, 3))])
def test_triangular_mean(peak, mean):
    assert simplify(E(Triangular("T", 0, 3, peak)) - mean) == 0


@pytest.mark.parametrize(
    ("make", "outside", "value"),
    [
        (lambda: LogLogistic("X", 1, 2), -1, 0),
        (lambda: Gompertz("X", 1, 1), -1, 0),
        (lambda: Maxwell("X", 1), -1, 0),
        (lambda: Levy("X", 0, 1), -1, 0),
        (lambda: LogCauchy("X", 0, 1), -1, 0),
        (lambda: LogitNormal("X", 0, 1), -1, 0),
        (lambda: LogitNormal("X", 0, 1), 2, 1),
        (lambda: GaussianInverse("X", 1, 2), -1, 0),
        (lambda: BoundedPareto("X", 2, 1, 3), 5, 1),
        (lambda: PowerFunction("X", 2, 0, 1), 3, 1),
        (lambda: WignerSemicircle("X", 2), 3, 1),
    ],
)
def test_cdf_outside_of_the_support(make, outside, value):
    assert cdf(make())(outside) == value


def test_cdf_inside_of_the_support():
    assert cdf(LogLogistic("X", 1, 2))(1) == S.Half
    assert cdf(LogitNormal("X", 0, 1))(HALF) == S.Half
    assert cdf(PowerFunction("X", 2, 0, 1))(HALF) == Rational(1, 4)


def test_moments_without_a_moment_generating_function():
    assert simplify(E(LogNormal("L", 0, 1)) - exp(HALF)) == 0
    # b/(a - 1)
    assert simplify(E(GammaInverse("I", 3, 1)) - HALF) == 0


def test_mass_outside_of_the_support():
    mass = density(Geometric("G", Rational(1, 3)))
    assert mass(0) == mass(-1) == mass(HALF) == 0
    assert mass(2) == Rational(2, 9)
    assert density(Poisson("Q", 3))(HALF) == 0
    assert density(Poisson("Q", 3))(0) == exp(-3)


def test_infinite_mean_of_zeta():
    # The terms are 1/(x*zeta(2)).
    assert E(Zeta("Z", 2)) == oo


def test_entropy_of_a_certain_outcome():
    assert entropy(Bernoulli("B", 1)) == 0
