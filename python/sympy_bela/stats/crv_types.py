"""SymPy's ``sympy.stats.crv_types``: the continuous distributions and
their random variables. The densities, transforms and checks are in Rust
(``bela_stats``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import S
from sympy_bela.core import sympify as _sympify
from sympy_bela.sets.sets import Interval
from sympy_bela.stats._types import make_classes as _make_classes
from sympy_bela.stats.crv import SingleContinuousDistribution
from sympy_bela.stats.rv import _new

oo = S.Infinity

__all__ = [
    "Arcsin",
    "Benini",
    "Beta",
    "BetaNoncentral",
    "BetaPrime",
    "BoundedPareto",
    "Cauchy",
    "Chi",
    "ChiNoncentral",
    "ChiSquared",
    "ContinuousRV",
    "Dagum",
    "Davis",
    "Erlang",
    "ExGaussian",
    "Exponential",
    "ExponentialPower",
    "FDistribution",
    "FisherZ",
    "Frechet",
    "Gamma",
    "GammaInverse",
    "GaussianInverse",
    "Gompertz",
    "Gumbel",
    "Kumaraswamy",
    "Laplace",
    "Levy",
    "LogCauchy",
    "LogLogistic",
    "LogNormal",
    "Logistic",
    "LogitNormal",
    "Lomax",
    "Maxwell",
    "Moyal",
    "Nakagami",
    "Normal",
    "Pareto",
    "PowerFunction",
    "QuadraticU",
    "RaisedCosine",
    "Rayleigh",
    "Reciprocal",
    "ShiftedGompertz",
    "StudentT",
    "Trapezoidal",
    "Triangular",
    "Uniform",
    "UniformSum",
    "VonMises",
    "Wald",
    "Weibull",
    "WignerSemicircle",
]


class ContinuousDistributionHandmade(SingleContinuousDistribution):
    __slots__ = ()
    _argnames = ("pdf",)

    def __new__(cls, pdf, set=Interval(-oo, oo)):  # noqa: B008  (SymPy's default)
        return _new(cls, pdf, set)

    @property
    def pdf(self):
        return self.args[0]

    @property
    def set(self):
        return self.args[1]

    @staticmethod
    def check(pdf, set):
        _st.dist_check(_st.new("ContinuousDistributionHandmade", pdf, set))


class FrechetDistribution(SingleContinuousDistribution):
    __slots__ = ()
    _argnames = ("a", "s", "m")

    def __new__(cls, a, s=1, m=0):
        return _new(cls, _sympify(a), _sympify(s), _sympify(m))

    @staticmethod
    def check(a, s, m):
        _st.dist_check(_st.new("FrechetDistribution", *map(_sympify, (a, s, m))))


_r._register_more(
    {
        "ContinuousDistributionHandmade": ContinuousDistributionHandmade,
        "FrechetDistribution": FrechetDistribution,
    }
)
_make_classes(
    globals(),
    "crv_types",
    SingleContinuousDistribution,
    own=("ContinuousDistributionHandmade", "FrechetDistribution"),
)


ContinuousRV = _r._native_function("ContinuousRV", sys.modules[__name__])


Arcsin = _r._native_function("Arcsin", sys.modules[__name__])


Benini = _r._native_function("Benini", sys.modules[__name__])


Beta = _r._native_function("Beta", sys.modules[__name__])


BetaNoncentral = _r._native_function("BetaNoncentral", sys.modules[__name__])


BetaPrime = _r._native_function("BetaPrime", sys.modules[__name__])


BoundedPareto = _r._native_function("BoundedPareto", sys.modules[__name__])


Cauchy = _r._native_function("Cauchy", sys.modules[__name__])


Chi = _r._native_function("Chi", sys.modules[__name__])


ChiNoncentral = _r._native_function("ChiNoncentral", sys.modules[__name__])


ChiSquared = _r._native_function("ChiSquared", sys.modules[__name__])


Dagum = _r._native_function("Dagum", sys.modules[__name__])


Davis = _r._native_function("Davis", sys.modules[__name__])


Erlang = _r._native_function("Erlang", sys.modules[__name__])


ExGaussian = _r._native_function("ExGaussian", sys.modules[__name__])


Exponential = _r._native_function("Exponential", sys.modules[__name__])


ExponentialPower = _r._native_function("ExponentialPower", sys.modules[__name__])


FDistribution = _r._native_function("FDistribution", sys.modules[__name__])


FisherZ = _r._native_function("FisherZ", sys.modules[__name__])


Frechet = _r._native_function("Frechet", sys.modules[__name__])


Gamma = _r._native_function("Gamma", sys.modules[__name__])


GammaInverse = _r._native_function("GammaInverse", sys.modules[__name__])


Gumbel = _r._native_function("Gumbel", sys.modules[__name__])


Gompertz = _r._native_function("Gompertz", sys.modules[__name__])


Kumaraswamy = _r._native_function("Kumaraswamy", sys.modules[__name__])


Levy = _r._native_function("Levy", sys.modules[__name__])


LogCauchy = _r._native_function("LogCauchy", sys.modules[__name__])


Logistic = _r._native_function("Logistic", sys.modules[__name__])


LogLogistic = _r._native_function("LogLogistic", sys.modules[__name__])


LogitNormal = _r._native_function("LogitNormal", sys.modules[__name__])


LogNormal = _r._native_function("LogNormal", sys.modules[__name__])


Lomax = _r._native_function("Lomax", sys.modules[__name__])


Maxwell = _r._native_function("Maxwell", sys.modules[__name__])


Moyal = _r._native_function("Moyal", sys.modules[__name__])


Nakagami = _r._native_function("Nakagami", sys.modules[__name__])


Normal = _r._native_function("Normal", sys.modules[__name__])


GaussianInverse = _r._native_function("GaussianInverse", sys.modules[__name__])


Wald = GaussianInverse


Pareto = _r._native_function("Pareto", sys.modules[__name__])


PowerFunction = _r._native_function("PowerFunction", sys.modules[__name__])


QuadraticU = _r._native_function("QuadraticU", sys.modules[__name__])


RaisedCosine = _r._native_function("RaisedCosine", sys.modules[__name__])


Rayleigh = _r._native_function("Rayleigh", sys.modules[__name__])


Reciprocal = _r._native_function("Reciprocal", sys.modules[__name__])


ShiftedGompertz = _r._native_function("ShiftedGompertz", sys.modules[__name__])


StudentT = _r._native_function("StudentT", sys.modules[__name__])


Trapezoidal = _r._native_function("Trapezoidal", sys.modules[__name__])


Triangular = _r._native_function("Triangular", sys.modules[__name__])


Uniform = _r._native_function("Uniform", sys.modules[__name__])


UniformSum = _r._native_function("UniformSum", sys.modules[__name__])


VonMises = _r._native_function("VonMises", sys.modules[__name__])


Weibull = _r._native_function("Weibull", sys.modules[__name__])


WignerSemicircle = _r._native_function("WignerSemicircle", sys.modules[__name__])

Laplace = _r._native_function("Laplace", sys.modules[__name__])
