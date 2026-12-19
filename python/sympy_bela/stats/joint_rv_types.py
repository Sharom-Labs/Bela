"""SymPy's ``sympy.stats.joint_rv_types``: the multivariate distributions
and their joint random variables. The densities, sets and checks are in
Rust (``bela_stats``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import S
from sympy_bela.core import sympify as _sympify
from sympy_bela.stats.joint_rv import JointDistribution, JointPSpace, MarginalDistribution
from sympy_bela.stats.rv import _symbol_converter

__all__ = [
    "Dirichlet",
    "GeneralizedMultivariateLogGamma",
    "GeneralizedMultivariateLogGammaOmega",
    "JointRV",
    "Multinomial",
    "MultivariateBeta",
    "MultivariateEwens",
    "MultivariateLaplace",
    "MultivariateNormal",
    "MultivariateT",
    "NegativeMultinomial",
    "NormalGamma",
]

_DISCRETE = (
    "MultivariateEwensDistribution",
    "MultinomialDistribution",
    "NegativeMultinomialDistribution",
)


def _pdf(self, *args):
    return _st.dist_call(self, *args)


def _check(name):
    def check(*args):
        _st.dist_check(_st.new(name, *map(_sympify, args)))

    return staticmethod(check)


def _make():
    made = {}
    for name, mod in _st.classes():
        if mod != "joint_rv_types":
            continue
        argnames = tuple(_st.argnames(name)[0])
        ns = {"__slots__": (), "__module__": __name__, "_argnames": argnames}
        if "pdf" not in argnames:
            ns["pdf"] = _pdf
            ns["check"] = _check(name)
        discrete = name in _DISCRETE
        ns["is_Continuous"] = not discrete
        if discrete:
            ns["is_Discrete"] = True
        made[name] = type(name, (JointDistribution,), ns)
    _r._register_more(made)
    globals().update(made)
    return made


_CLASSES = _make()


def multivariate_rv(cls, sym, *args):
    from sympy_bela.matrices.immutable import ImmutableMatrix

    args = [ImmutableMatrix(a) if isinstance(a, list) else _sympify(a) for a in args]
    name = cls if isinstance(cls, str) else cls.__name__
    return _st.multivariate_rv(_symbol_converter(sym), name, args)


marginal_distribution = _r._native_function(
    "marginal_distribution", sys.modules[__name__]
)


def JointRV(symbol, pdf, _set=None):
    """A joint random variable with the density ``pdf`` in the components
    ``symbol[i]``."""
    from sympy_bela.core.function import Lambda
    from sympy_bela.tensor.indexed import Indexed, IndexedBase

    symbol = _sympify(symbol)
    syms = [
        i
        for i in pdf.free_symbols
        if isinstance(i, Indexed) and i.base == IndexedBase(symbol)
    ]
    syms = tuple(sorted(syms, key=lambda index: index.args[1]))
    _set = S.Reals ** len(syms)
    pdf = Lambda(syms, pdf)
    dist = _CLASSES["JointDistributionHandmade"](pdf, _set)
    jrv = JointPSpace(symbol, dist).value
    from sympy_bela.stats.rv import random_symbols

    if len(random_symbols(pdf)) != 0:
        dist = MarginalDistribution(dist, (jrv,))
        return JointPSpace(symbol, dist).value
    return jrv


MultivariateNormal = _r._native_function("MultivariateNormal", sys.modules[__name__])


MultivariateLaplace = _r._native_function("MultivariateLaplace", sys.modules[__name__])


MultivariateT = _r._native_function("MultivariateT", sys.modules[__name__])


NormalGamma = _r._native_function("NormalGamma", sys.modules[__name__])


MultivariateBeta = _r._native_function("MultivariateBeta", sys.modules[__name__])


Dirichlet = MultivariateBeta


MultivariateEwens = _r._native_function("MultivariateEwens", sys.modules[__name__])


GeneralizedMultivariateLogGamma = _r._native_function(
    "GeneralizedMultivariateLogGamma", sys.modules[__name__]
)


def GeneralizedMultivariateLogGammaOmega(syms, omega, v, lamda, mu):
    from sympy_bela.core import Rational
    from sympy_bela.core.power import Pow
    from sympy_bela.matrices.dense import Matrix, ones
    from sympy_bela.stats.rv import _value_check

    _value_check(
        (omega.is_square, isinstance(omega, Matrix)), "omega must be a square matrix"
    )
    for val in omega.values():
        _value_check(
            (val >= 0, val <= 1),
            "all values in matrix must be between 0 and 1(both inclusive).",
        )
    _value_check(
        omega.diagonal().equals(ones(1, omega.shape[0])),
        "all the elements of diagonal should be 1.",
    )
    _value_check(
        (omega.shape[0] == len(lamda), len(lamda) == len(mu)),
        "lamda, mu should be of same length and omega should  be of shape (length of lamda, length of mu)",
    )
    _value_check(
        len(lamda) > 1, "the distribution should have at least two random variables."
    )
    delta = Pow(Rational(omega.det()), Rational(1, len(lamda) - 1))
    return GeneralizedMultivariateLogGamma(syms, delta, v, lamda, mu)


Multinomial = _r._native_function("Multinomial", sys.modules[__name__])


NegativeMultinomial = _r._native_function("NegativeMultinomial", sys.modules[__name__])
