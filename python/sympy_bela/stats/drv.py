"""SymPy's ``sympy.stats.drv``: discrete random variables, their domains,
distributions and probability spaces (computed in Rust)."""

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
    "ConditionalDiscreteDomain",
    "DiscreteDistribution",
    "DiscreteDomain",
    "DiscretePSpace",
    "ProductDiscreteDomain",
    "SingleDiscreteDistribution",
    "SingleDiscreteDomain",
    "SingleDiscretePSpace",
]


class DiscreteDistribution(Distribution):
    __slots__ = ()

    def __call__(self, *args):
        return self.pdf(*args)


class SingleDiscreteDistribution(DiscreteDistribution, NamedArgsMixin):
    """A discrete distribution of a single variable, the superclass of the
    distributions of ``drv_types``."""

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

    def __call__(self, *args):
        return self.pdf(*args)


class DiscreteDomain(RandomDomain):
    """A domain with discrete support with step size one."""

    __slots__ = ()
    is_Discrete = True


class SingleDiscreteDomain(DiscreteDomain, SingleDomain):
    __slots__ = ()


class ConditionalDiscreteDomain(DiscreteDomain, ConditionalDomain):
    """A domain with discrete support restricted by a condition."""

    __slots__ = ()


class DiscretePSpace(PSpace):
    __slots__ = ()
    is_real = True
    is_Discrete = True

    @property
    def pdf(self):
        return _st.pspace_pdf(self)


class ProductDiscreteDomain(ProductDomain, DiscreteDomain):
    __slots__ = ()

    def as_boolean(self):
        return _st.domain_as_boolean(self)


class SingleDiscretePSpace(DiscretePSpace, SinglePSpace):
    """A discrete probability space over a single univariate variable."""

    __slots__ = ()
    is_real = True

    @property
    def set(self):
        return self.distribution.set

    @property
    def domain(self):
        return _st.pspace_domain(self)

    def sample(self, size=(), library="scipy", seed=None):
        """A dict from the random symbol to a realization."""
        return {self.value: self.distribution.sample(size, library=library, seed=seed)}


_r._register_more(
    {
        c.__name__: c
        for c in (
            DiscreteDistribution,
            SingleDiscreteDistribution,
            DiscreteDomain,
            SingleDiscreteDomain,
            ConditionalDiscreteDomain,
            DiscretePSpace,
            ProductDiscreteDomain,
            SingleDiscretePSpace,
        )
    }
)

_r._native_install(SingleDiscreteDistribution, "SingleDiscreteDistribution")
_r._native_install(SingleDiscretePSpace, "SingleDiscretePSpace")

# Shared method shapes; class and inherited-member identity stay in the adapters.
for _cls in (SingleDiscreteDomain,):
    _r._native_install(_cls, _cls.__name__)
del _cls

for _cls in (DiscretePSpace,):
    _r._native_install(_cls, _cls.__name__)
del _cls
