"""SymPy's ``sympy.stats.crv``: continuous random variables, their domains,
distributions and probability spaces (computed in Rust)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.stats.rv import (
    ConditionalDomain,
    Distribution,
    NamedArgsMixin,
    ProductDomain,
    PSpace,
    RandomDomain,
    SingleDomain,
    SinglePSpace,
    _new,
)

__all__ = [
    "ConditionalContinuousDomain",
    "ContinuousDistribution",
    "ContinuousDomain",
    "ContinuousPSpace",
    "ProductContinuousDomain",
    "SingleContinuousDistribution",
    "SingleContinuousDomain",
    "SingleContinuousPSpace",
    "reduce_rational_inequalities_wrap",
]


class ContinuousDomain(RandomDomain):
    """A domain with continuous support, represented by symbols and
    Intervals."""

    __slots__ = ()
    is_Continuous = True

    def as_boolean(self):
        return _st.domain_as_boolean(self)


class SingleContinuousDomain(ContinuousDomain, SingleDomain):
    """A univariate domain with continuous support."""

    __slots__ = ()


class ProductContinuousDomain(ProductDomain, ContinuousDomain):
    """A collection of independent domains with continuous support."""

    __slots__ = ()


class ConditionalContinuousDomain(ContinuousDomain, ConditionalDomain):
    """A domain with continuous support restricted by a condition."""

    __slots__ = ()


class ContinuousDistribution(Distribution):
    __slots__ = ()

    def __call__(self, *args):
        return self.pdf(*args)


class SingleContinuousDistribution(ContinuousDistribution, NamedArgsMixin):
    """A continuous distribution of a single variable, the superclass of
    the distributions of ``crv_types``."""

    def __new__(cls, *args):
        return _new(cls, *args)

    @staticmethod
    def check(*args):
        pass

    @property
    def set(self):
        return _st.dist_set(self)

    def pdf(self, x):
        return _st.dist_pdf(self, x)

    def _cdf(self, x):
        return None

    def _characteristic_function(self, t):
        return None

    def _moment_generating_function(self, t):
        return None

    def _quantile(self, x):
        return None


class ContinuousPSpace(PSpace):
    """A continuous probability space, a ContinuousDomain and a PDF."""

    __slots__ = ()
    is_Continuous = True
    is_real = True

    @property
    def pdf(self):
        return _st.pspace_pdf(self)

    def conditional_space(self, condition, normalize=True, **kwargs):
        return _st.pspace_conditional_space(self, condition)


class SingleContinuousPSpace(ContinuousPSpace, SinglePSpace):
    """A continuous probability space over a single univariate variable:
    a Symbol and a SingleContinuousDistribution."""

    __slots__ = ()

    @property
    def set(self):
        return self.distribution.set

    @property
    def domain(self):
        return _st.pspace_domain(self)

    def sample(self, size=(), library="scipy", seed=None):
        """A dict from the random symbol to a realization."""
        return {self.value: self.distribution.sample(size, library=library, seed=seed)}


def _reduce_inequalities(conditions, var, **kwargs):
    from sympy_bela.polys.polyerrors import PolynomialError
    from sympy_bela.solvers.inequalities import reduce_rational_inequalities

    try:
        return reduce_rational_inequalities(conditions, var, **kwargs)
    except PolynomialError:
        raise ValueError(f"Reduction of condition failed {conditions[0]}\n") from None


_r._register_more(
    {
        c.__name__: c
        for c in (
            ContinuousDomain,
            SingleContinuousDomain,
            ProductContinuousDomain,
            ConditionalContinuousDomain,
            ContinuousDistribution,
            SingleContinuousDistribution,
            ContinuousPSpace,
            SingleContinuousPSpace,
        )
    }
)

_r._native_install(SingleContinuousDistribution, "SingleContinuousDistribution")
_r._native_install(ContinuousPSpace, "ContinuousPSpace")
_r._native_install(SingleContinuousPSpace, "SingleContinuousPSpace")

# Shared method shapes; class and inherited-member identity stay in the adapters.
for _cls in (
    SingleContinuousDomain,
    ProductContinuousDomain,
    ConditionalContinuousDomain,
):
    _r._native_install(_cls, _cls.__name__)
del _cls

for _cls in (ContinuousPSpace,):
    _r._native_install(_cls, _cls.__name__)
del _cls

for _cls in (
    SingleContinuousDomain,
    ProductContinuousDomain,
    ConditionalContinuousDomain,
):
    _r._native_install(_cls, _cls.__name__)
del _cls

reduce_rational_inequalities_wrap = _r._native_function(
    "reduce_rational_inequalities_wrap", sys.modules[__name__]
)
