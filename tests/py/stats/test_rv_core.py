"""Random symbols, spaces and the queries of sympy.stats (P, E, density,
cdf, variance, ...) on single continuous, discrete and finite random
variables, against SymPy."""

import json
import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.stats import (
    Beta,
    Normal,
    P,
    Rayleigh,
    Reciprocal,
    Uniform,
    cdf,
    density,
)


def test_uniform_probability_with_symbolic_location_and_positive_width():
    location = sympy_bela.Symbol("location", real=True)
    width = sympy_bela.Symbol("width", positive=True)
    x = Uniform("x", location, location + width)
    assert P(x < location) == 0
    assert P(x > location + width) == 0
    assert sympy_bela.cancel(P(x < location + width / 2) - sympy_bela.S.Half) == 0


PRELUDE = """
from {M} import *
from {M}.stats import *
from {M}.stats.rv import RandomSymbol, PSpace, IndependentProductPSpace, Density
from {M}.stats.crv_types import NormalDistribution
from {M}.stats.frv_types import DieDistribution
x, y, z, p, t = symbols('x y z p t')
xr = Symbol('xr', real=True)
mu = Symbol('mu', real=True)
sigma = Symbol('sigma', positive=True)
lam = Symbol('lambda', positive=True)
X = Normal('X', 0, 1)
Y = Normal('Y', mu, sigma)
Z = Exponential('Z', lam)
U = Uniform('U', 0, 2)
D = Die('D', 6)
D2 = Die('D2', 4)
C = Coin('C')
B = Binomial('B', 3, S(1)/3)
G = Geometric('G', S(1)/3)
Po = Poisson('Po', 2)
"""

CASES = [
    "X",
    "X.pspace",
    "X.pspace.domain",
    "X.pspace.domain.set",
    "X.symbol",
    "X.is_real, X.is_finite, X.is_positive",
    "2*X + 1",
    "(2*X).diff(X)",
    "random_symbols(2*X + Y)",
    "pspace(2*X + 1) == X.pspace",
    "density(X)",
    "density(X)(x)",
    "density(Y)(xr)",
    "density(2*X + 1)(xr)",
    "density(X**2)(xr)",
    "E(X)",
    "E(X**2)",
    "E(Y)",
    "E(2*Y + 3)",
    "variance(Y)",
    "variance(2*Y + 3)",
    "std(Y)",
    "skewness(X)",
    "kurtosis(X)",
    "moment(X, 4)",
    "cmoment(Y, 2)",
    "smoment(X, 2)",
    "P(X > 0)",
    "P(X**2 < 1)",
    "P(Y > mu)",
    "P(Eq(X, 0))",
    "P(Ne(X, 0))",
    "cdf(X)(xr)",
    "cdf(Z)(z)",
    "cdf(U)(z)",
    "characteristic_function(X)(t)",
    "moment_generating_function(Z)(t)",
    "quantile(X)(p)",
    "quantile(Z)(p)",
    "where(X**2 <= 1)",
    "where(X**2 <= 1).set",
    "where(And(X**2 <= 1, X >= 0)).set",
    "given(X, X > 0).pspace.domain.set",
    "E(X, X > 0)",
    "E(Y, Eq(Y, mu))",
    "E(2*Y + 1, Eq(Y, mu))",
    "E(X, Eq(X, 1))",
    "E(X, Eq(X, 0))",
    "given(X, Eq(X, 1))",
    "density(given(X, X >= 0))(z)",
    "median(X)",
    "median(Z)",
    "E(Z)",
    "variance(Z)",
    "P(Z > 1)",
    "E(U)",
    "variance(U)",
    "P(U < 1)",
    "E(X + Z)",
    "variance(X + Z)",
    "covariance(X, X)",
    "covariance(2*X + Z, X)",
    "correlation(X, X + Z)",
    "density(D).dict",
    "density(2*D).dict",
    "E(D)",
    "variance(D)",
    "P(D > 3)",
    "P(Eq(D, 5), D > 2)",
    "P(D > D2)",
    "E(D + D2)",
    "density(D + D2).dict",
    "cdf(D)",
    "where(D < 3).set",
    "given(D, D > 3).pspace.domain.set",
    "E(D, D > 3)",
    "median(D)",
    "density(C).dict",
    "P(Eq(C, C.symbol))",
    "density(B).dict",
    "E(B)",
    "variance(B)",
    "E(G)",
    "variance(G)",
    "P(G > 2)",
    "E(Po)",
    "variance(Po)",
    "P(Po > 2)",
    "density(Po)(3)",
    "cdf(G)(3)",
    "moment_generating_function(Po)(t)",
    "Probability(X > 1)",
    "Expectation(X + Y)",
    "Expectation(X + Y).expand()",
    "Expectation(X + Y).doit()",
    "Expectation(x*X + Y).expand()",
    "Variance(X + Y).expand()",
    "Variance(x*X).expand()",
    "Covariance(X, Y)",
    "Covariance(x*X, y*Y).expand()",
    "Variance(X).rewrite(Expectation)",
    "Covariance(X, Y).rewrite(Expectation)",
    "Moment(X, 3, 1).rewrite(Expectation)",
    "Moment(X, 3, 1).doit()",
    "CentralMoment(Y, 2).doit()",
    "Probability(X > 1).rewrite(Integral)",
    "Expectation(X).rewrite(Integral)",
    "NormalDistribution(0, 1)",
    "NormalDistribution(0, 1).pdf(x)",
    "NormalDistribution(0, 1).set",
    "DieDistribution(6).dict",
    "DieDistribution(6).pmf(3)",
    "RandomSymbol(x)",
    "RandomSymbol(x).pspace == PSpace()",
    "E(RandomSymbol(x))",
    "Normal('X', 0, -1)",
    "Exponential('Z', -1)",
    "Die('D', 0)",
    "P(1)",
    "E(5)",
    "variance(3)",
    "independent(X, Y)",
    "dependent(X, 2*X)",
    "IndependentProductPSpace(X.pspace, Z.pspace)",
    "pspace(X + Z)",
]


def show(M, r):
    if isinstance(r, (list, tuple)):
        return [show(M, t) for t in r]
    if isinstance(r, (set, frozenset)):
        return sorted(show(M, t) for t in r)
    if isinstance(r, dict):
        return sorted([show(M, k), show(M, v)] for k, v in r.items())
    if hasattr(r, "args"):
        # Dummies compare by name: their indices differ between runs.
        return re.sub(r", dummy_index=\d+", "", M.srepr(r))
    return repr(r)


def run(M, expr):
    ns = {}
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    try:
        return show(M, eval(expr, ns))
    except (
        ValueError,
        TypeError,
        IndexError,
        NotImplementedError,
        AttributeError,
    ) as e:
        return type(e).__name__


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["stats_rv_core", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    )
    if expr == "density(X**2)(xr)":
        # The unguarded reference density is positive even at negative xr.
        b = sympy_bela
        u = b.Symbol("xr", real=True)
        x = Normal("X", 0, 1)
        pdf = density(x**2)(u)
        assert pdf.subs(u, -1) == 0
        assert (pdf.subs(u, 1) - b.exp(-b.S.Half) / b.sqrt(2 * b.pi)).simplify() == 0
        return
    assert got == expected


@pytest.mark.parametrize("x", [sympy_bela.Rational(-1, 8), sympy_bela.Rational(9, 8)])
def test_beta_density_support(x):
    X = Beta("X", 2, 3)
    assert density(X)(x) == 0


@pytest.mark.parametrize("x", [sympy_bela.Rational(-1, 8), sympy_bela.Rational(9, 8)])
def test_affine_beta_density_support(x):
    X = Beta("X", 2, 3)
    assert density(2 * X - 1)(2 * x - 1) == 0


def test_beta_cdf_saturates_and_agrees_with_probability():
    X = Beta("X", 2, 3)
    F = cdf(X)
    assert F(sympy_bela.Rational(9, 8)) == P(X <= sympy_bela.Rational(9, 8)) == 1
    assert F(sympy_bela.Rational(-1, 8)) == 0
    assert F(sympy_bela.Rational(1, 2)) == sympy_bela.Rational(11, 16)


def test_rayleigh_cdf_is_zero_below_support():
    X = Rayleigh("X", 2)
    F = cdf(X)
    assert F(-1) == P(X <= -1) == 0
    assert F(0) == 0
    assert F(2) == 1 - sympy_bela.exp(-sympy_bela.S.Half)


def test_reciprocal_cdf_saturates_at_both_bounds():
    X = Reciprocal("X", 2, 8)
    F = cdf(X)
    assert F(1) == F(2) == 0
    assert F(8) == F(16) == 1
    assert sympy_bela.expand_log(F(4)) == sympy_bela.S.Half


@pytest.mark.parametrize("assumptions", [{}, {"real": True}])
def test_symbolic_exponential_threshold_respects_support(assumptions):
    from sympy_bela.sympy.stats import Exponential

    M = sympy_bela
    rate = M.Symbol("rate", positive=True)
    z = M.Symbol("z", **assumptions)
    x = Exponential("x", rate)
    above, below = P(x > z), P(x < z)
    for point, tail in [(-1, M.S.One), (0, M.S.One), (2, M.exp(-2 * rate))]:
        assert above.subs(z, point).doit().equals(tail) is True
        assert below.subs(z, point).doit().equals(1 - tail) is True


def test_given_random_variable_freezes_its_observed_value():
    from sympy_bela.sympy import I, exp, pi, sqrt, symbols
    from sympy_bela.sympy.stats import Normal, density

    x = Normal("X", 0, 2)
    y = Normal("Y", 0, 3)
    z = symbols("z", real=True)
    # Given Y, X + Y is Gaussian with mean equal to the observed Y and
    # standard deviation 2, not the convolution of the two original laws.
    observed = symbols("Y")
    result = density(x + y, y)(z)
    for value in (-2, 0, 3):
        expected = sqrt(2) * exp(-(z - value) ** 2 / 8) / (4 * sqrt(pi))
        assert result.subs(observed, value).equals(expected) is True
    # A nonreal point is not an observation of the real random variable.
    assert result.subs(observed, I) == 0
