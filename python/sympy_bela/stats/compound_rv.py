"""SymPy's ``sympy.stats.compound_rv``: distributions with random
parameters and their probability spaces (computed in Rust)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.stats.rv import (
    Distribution,
    NamedArgsMixin,
    PSpace,
    _new,
    _symbol_converter,
)


class CompoundPSpace(PSpace):
    """A temporary Probability Space for the Compound Distribution: the
    distribution of a random variable with random parameters, computed
    in the space of its marginal distribution."""

    __slots__ = ()

    def __new__(cls, s, distribution):
        return _new(cls, _symbol_converter(s), distribution)

    @property
    def value(self):
        return _st.pspace_value(self)

    @property
    def symbol(self):
        return self.args[0]

    @property
    def is_Finite(self):
        return _st.pspace_kind(self)[0]

    @property
    def is_Continuous(self):
        return _st.pspace_kind(self)[1]

    @property
    def is_Discrete(self):
        return _st.pspace_kind(self)[2]

    @property
    def distribution(self):
        return self.args[1]

    @property
    def pdf(self):
        return _st.pspace_pdf(self)

    @property
    def set(self):
        return self.distribution.set

    @property
    def domain(self):
        return _st.pspace_domain(self)

    def compute_density(self, expr, *, compound_evaluate=True, **kwargs):
        return _st.pspace_compute_density(self, expr)

    def compute_cdf(self, expr, *, compound_evaluate=True, **kwargs):
        return _st.pspace_compute_cdf(self, expr)

    def probability(self, condition, *, compound_evaluate=True, **kwargs):
        return _st.pspace_probability(self, condition)

    def conditional_space(self, condition, *, compound_evaluate=True, **kwargs):
        return _st.pspace_conditional_space(self, condition)


class CompoundDistribution(Distribution, NamedArgsMixin):
    """A distribution whose parameters are random variables."""

    def __new__(cls, dist):
        return _new(cls, dist)

    @property
    def set(self):
        return self.args[0].set

    @property
    def is_Continuous(self):
        return _st.compound_kind(self)[0]

    @property
    def is_Finite(self):
        return _st.compound_kind(self)[2]

    @property
    def is_Discrete(self):
        return _st.compound_kind(self)[1]


_r._register_more(
    {"CompoundPSpace": CompoundPSpace, "CompoundDistribution": CompoundDistribution}
)

for _cls in (
    CompoundDistribution,
    CompoundPSpace,
):
    _r._native_install(_cls, _cls.__name__)
del _cls
