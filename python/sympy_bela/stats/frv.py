"""SymPy's ``sympy.stats.frv``: finite random variables, their domains,
distributions and probability spaces (computed in Rust)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela import _runtime
from sympy_bela.containers import Dict as _Dict
from sympy_bela.core import sympify  # noqa: F401 (FiniteDensity's live `sympify`)
from sympy_bela.core import sympify as _sympify
from sympy_bela.core.singleton import S  # noqa: F401 - shared kernel's live source global
from sympy_bela.sets.sets import FiniteSet
from sympy_bela.stats.rv import (
    ConditionalDomain,
    Distribution,
    IndependentProductPSpace,
    NamedArgsMixin,
    ProductDomain,
    PSpace,
    RandomDomain,
    SinglePSpace,
    _new,
    rv_subs,  # noqa: F401 - shared kernel's live source global
)

__all__ = [
    "ConditionalFiniteDomain",
    "FiniteDensity",
    "FiniteDomain",
    "FinitePSpace",
    "ProductFiniteDomain",
    "ProductFinitePSpace",
    "SingleFiniteDistribution",
    "SingleFiniteDomain",
    "SingleFinitePSpace",
]

# The registered class key (its `__call__` reads the live `sympify` above).
_FINITE_DENSITY = "sympy.stats.frv.FiniteDensity"


class FiniteDensity(dict):
    """
    A domain with Finite Density.
    """

    dict = property(lambda self: _runtime.obj_property(self, _FINITE_DENSITY, "dict"))


_r._native_install(FiniteDensity, "FiniteDensity")


def _elements(domain):
    return [frozenset(e) for e in _st.domain_elements(domain)]


class FiniteDomain(RandomDomain):
    """A domain with discrete finite support, represented by a
    FiniteSet."""

    __slots__ = ()
    is_Finite = True

    @property
    def elements(self):
        return FiniteSet(*_elements(self))

    @property
    def dict(self):
        return FiniteSet(*[_Dict(dict(el)) for el in _elements(self)])

    def __contains__(self, other):
        return other in _elements(self)

    def __iter__(self):
        return iter(_elements(self))


class SingleFiniteDomain(FiniteDomain):
    """A FiniteDomain over a single symbol/set."""

    __slots__ = ()

    def __new__(cls, symbol, set):
        if not isinstance(set, FiniteSet):
            set = FiniteSet(*set)
        return _new(cls, symbol, set)

    @property
    def symbol(self):
        return self.args[0]

    @property
    def set(self):
        return self.args[1]

    def __contains__(self, other):
        sym, val = next(iter(other))
        return sym == self.symbol and val in self.set


class ProductFiniteDomain(ProductDomain, FiniteDomain):
    """A finite domain of several other FiniteDomains."""

    __slots__ = ()


class ConditionalFiniteDomain(ConditionalDomain, ProductFiniteDomain):
    """A FiniteDomain restricted by a condition."""

    __slots__ = ()

    def __new__(cls, domain, condition):
        if condition is True:
            return domain
        return _new(cls, domain, condition)

    def _test(self, elem):
        return _st.domain_test(self, tuple(elem))

    def __contains__(self, other):
        return other in self.fulldomain and self._test(other)


class SingleFiniteDistribution(Distribution, NamedArgsMixin):
    def __new__(cls, *args):
        return _new(cls, *map(_sympify, args))

    @staticmethod
    def check(*args):
        pass

    @property
    def dict(self):
        return _st.dist_dict(self)

    def pmf(self, *args):
        from sympy_bela.core import Basic
        from sympy_bela.core.sympify import SympifyError

        x = _sympify(args[0]) if args else None
        if args and not isinstance(x, Basic):
            raise SympifyError(x)
        return _st.dist_pdf(self, *args)

    @property
    def set(self):
        s = _st.dist_set(self)
        if isinstance(s, FiniteSet):
            return set(s.args)
        return s

    @property
    def is_symbolic(self):
        return _st.finite_is_symbolic(self)

    @property
    def low(self):
        return _st.finite_low_high(self)[0]

    @property
    def high(self):
        return _st.finite_low_high(self)[1]

    values = property(lambda self: self.dict.values)
    items = property(lambda self: self.dict.items)

    @property
    def __iter__(self):
        return self.dict.__iter__

    @property
    def __getitem__(self):
        return self.dict.__getitem__

    def __call__(self, *args):
        return self.pmf(*args)

    def __contains__(self, other):
        return other in self.set


class FinitePSpace(PSpace):
    """A Finite Probability Space."""

    __slots__ = ()
    is_Finite = True

    def __new__(cls, domain, density):
        density = {_sympify(key): _sympify(val) for key, val in density.items()}
        return _new(cls, domain, _Dict(density))

    @property
    def _density(self):
        return dict(self.args[1])

    def sample(self, size=(), library="scipy", seed=None):
        """A dict from the random symbol to a realization."""
        return {self.value: self.distribution.sample(size, library, seed)}


class SingleFinitePSpace(SinglePSpace, FinitePSpace):
    """A single finite probability space, as of the Die, Bernoulli and
    Coin random variables."""

    __slots__ = ()

    def __new__(cls, s, distribution):
        return SinglePSpace.__new__(cls, s, distribution)

    @property
    def domain(self):
        return _st.pspace_domain(self)

    @property
    def _is_symbolic(self):
        return self.distribution.is_symbolic

    @property
    def distribution(self):
        return self.args[1]

    def pmf(self, expr):
        return self.distribution.pmf(expr)

    @property
    def _density(self):
        return _st.finite_density(self)


class ProductFinitePSpace(IndependentProductPSpace, FinitePSpace):
    """A collection of several independent finite probability spaces."""

    __slots__ = ()

    def __new__(cls, *spaces):
        return IndependentProductPSpace.__new__(cls, *spaces)

    @property
    def domain(self):
        return _st.pspace_domain(self)

    @property
    def _density(self):
        return _Dict(_st.finite_density(self))

    @property
    def density(self):
        return _Dict(self._density)


_r._register_more(
    {
        c.__name__: c
        for c in (
            FiniteDomain,
            SingleFiniteDomain,
            ProductFiniteDomain,
            ConditionalFiniteDomain,
            SingleFiniteDistribution,
            FinitePSpace,
            SingleFinitePSpace,
            ProductFinitePSpace,
        )
    }
)

_r._native_install(FinitePSpace, "FinitePSpace")
_r._native_install(SingleFinitePSpace, "SingleFinitePSpace")

# Shared method shapes; class and inherited-member identity stay in the adapters.
for _cls in (
    FiniteDomain,
    ConditionalFiniteDomain,
):
    _r._native_install(_cls, _cls.__name__)
del _cls

for _cls in (
    FinitePSpace,
    SingleFinitePSpace,
    ProductFinitePSpace,
):
    _r._native_install(_cls, _cls.__name__)
del _cls
