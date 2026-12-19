"""SymPy's ``sympy.stats.drv_types``: the discrete distributions and their
random variables. The mass functions, transforms and checks are in Rust
(``bela_stats``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import S
from sympy_bela.stats._types import make_classes as _make_classes
from sympy_bela.stats.drv import SingleDiscreteDistribution
from sympy_bela.stats.rv import _new

__all__ = [
    "FlorySchulz",
    "Geometric",
    "Hermite",
    "Logarithmic",
    "NegativeBinomial",
    "Poisson",
    "Skellam",
    "YuleSimon",
    "Zeta",
]


class DiscreteDistributionHandmade(SingleDiscreteDistribution):
    __slots__ = ()
    _argnames = ("pdf",)

    def __new__(cls, pdf, set=S.Integers):
        return _new(cls, pdf, set)

    @property
    def pdf(self):
        return self.args[0]

    @property
    def set(self):
        return self.args[1]

    @staticmethod
    def check(pdf, set):
        _st.dist_check(_st.new("DiscreteDistributionHandmade", pdf, set))


_r._register_more({"DiscreteDistributionHandmade": DiscreteDistributionHandmade})
_make_classes(
    globals(),
    "drv_types",
    SingleDiscreteDistribution,
    own=("DiscreteDistributionHandmade",),
)


DiscreteRV = _r._native_function("DiscreteRV", sys.modules[__name__])


FlorySchulz = _r._native_function("FlorySchulz", sys.modules[__name__])


Geometric = _r._native_function("Geometric", sys.modules[__name__])


Hermite = _r._native_function("Hermite", sys.modules[__name__])


Logarithmic = _r._native_function("Logarithmic", sys.modules[__name__])


NegativeBinomial = _r._native_function("NegativeBinomial", sys.modules[__name__])


Poisson = _r._native_function("Poisson", sys.modules[__name__])


Skellam = _r._native_function("Skellam", sys.modules[__name__])


YuleSimon = _r._native_function("YuleSimon", sys.modules[__name__])


Zeta = _r._native_function("Zeta", sys.modules[__name__])
