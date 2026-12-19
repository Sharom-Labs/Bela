"""SymPy's ``sympy.stats.frv_types``: the finite distributions and their
random variables. The mass functions, sets and checks are in Rust
(``bela_stats``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.containers import Dict as _Dict
from sympy_bela.core import Rational
from sympy_bela.core import sympify as _sympify
from sympy_bela.stats._types import make_classes as _make_classes
from sympy_bela.stats.frv import SingleFiniteDistribution
from sympy_bela.stats.rv import _new

__all__ = [
    "Bernoulli",
    "BetaBinomial",
    "Binomial",
    "Coin",
    "Die",
    "DiscreteUniform",
    "FiniteRV",
    "Hypergeometric",
    "IdealSoliton",
    "Rademacher",
    "RobustSoliton",
]


class FiniteDistributionHandmade(SingleFiniteDistribution):
    __slots__ = ()

    def __new__(cls, *args):
        return _new(cls, *args)

    @property
    def dict(self):
        return self.args[0]

    @staticmethod
    def check(density):
        _st.dist_check(_st.new("FiniteDistributionHandmade", _Dict(density)))


class DiscreteUniformDistribution(SingleFiniteDistribution):
    __slots__ = ()

    @staticmethod
    def check(*args):
        _st.dist_check(_st.new("DiscreteUniformDistribution", *map(_sympify, args)))

    @property
    def p(self):
        return Rational(1, len(self.args))


_r._register_more(
    {
        "FiniteDistributionHandmade": FiniteDistributionHandmade,
        "DiscreteUniformDistribution": DiscreteUniformDistribution,
    }
)
_make_classes(
    globals(),
    "frv_types",
    SingleFiniteDistribution,
    own=("FiniteDistributionHandmade", "DiscreteUniformDistribution"),
)


FiniteRV = _r._native_function("FiniteRV", sys.modules[__name__])


DiscreteUniform = _r._native_function("DiscreteUniform", sys.modules[__name__])


Die = _r._native_function("Die", sys.modules[__name__])


Bernoulli = _r._native_function("Bernoulli", sys.modules[__name__])


Coin = _r._native_function("Coin", sys.modules[__name__])


Binomial = _r._native_function("Binomial", sys.modules[__name__])


BetaBinomial = _r._native_function("BetaBinomial", sys.modules[__name__])


Hypergeometric = _r._native_function("Hypergeometric", sys.modules[__name__])


Rademacher = _r._native_function("Rademacher", sys.modules[__name__])


IdealSoliton = _r._native_function("IdealSoliton", sys.modules[__name__])


RobustSoliton = _r._native_function("RobustSoliton", sys.modules[__name__])
