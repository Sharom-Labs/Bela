"""SymPy's ``sympy.stats.joint_rv``: joint probability spaces,
distributions and random symbols, and marginal distributions (computed in
Rust)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import sympify as _sympify
from sympy_bela.stats.rv import (
    Distribution,
    NamedArgsMixin,
    ProductPSpace,
    RandomSymbol,
    _new,
    _symbol_converter,
)


def _matrices(args):
    from sympy_bela.matrices.immutable import ImmutableMatrix

    return [ImmutableMatrix(a) if isinstance(a, list) else _sympify(a) for a in args]


class JointPSpace(ProductPSpace):
    """A joint probability space: a symbol for the components and a
    distribution."""

    __slots__ = ()

    def __new__(cls, sym, dist):
        if isinstance(sym, str):
            sym = _symbol_converter(sym)
        return _new(cls, sym, dist)

    @property
    def set(self):
        return self.domain.set

    @property
    def symbol(self):
        return self.args[0]

    @property
    def distribution(self):
        return self.args[1]

    @property
    def value(self):
        return _st.pspace_value(self)

    @property
    def component_count(self):
        return _st.joint_component_count(self)

    @property
    def pdf(self):
        return _st.pspace_pdf(self)

    def where(self, condition):
        raise NotImplementedError()

    def compute_density(self, expr):
        raise NotImplementedError()

    def sample(self, size=(), library="scipy", seed=None):
        """A dict from the random symbol to a realization."""
        return {
            RandomSymbol(self.symbol, self): self.distribution.sample(
                size, library=library, seed=seed
            )
        }

    def probability(self, condition):
        raise NotImplementedError()


class JointDistribution(Distribution, NamedArgsMixin):
    """A joint distribution of the components of a joint random symbol."""

    _argnames = ("pdf",)

    def __new__(cls, *args):
        return _new(cls, *_matrices(args))

    @property
    def domain(self):
        from sympy_bela.stats.rv import ProductDomain

        return ProductDomain(self.symbols)

    @property
    def pdf(self):
        if "pdf" in type(self)._argnames:
            return self.args[type(self)._argnames.index("pdf")]
        raise AttributeError(f"'{type(self).__name__}' object has no attribute 'pdf'")

    @property
    def set(self):
        return _st.dist_set(self)

    def cdf(self, other):
        if not isinstance(other, dict):
            raise ValueError(f"{other} should be of type dict, got {type(other)}")  # noqa: TRY004  (SymPy raises ValueError)
        raise NotImplementedError("cdf of joint distributions")

    def sample(self, size=(), library="scipy", seed=None):
        """A random realization from the distribution."""
        return _st.dist_sample(self, size, library, seed)

    def __call__(self, *args):
        return _st.dist_call(self, *args)


class JointRandomSymbol(RandomSymbol):
    """A random symbol of a joint distribution, whose components index
    it."""

    __slots__ = ()

    def __getitem__(self, key):
        return _st.joint_getitem(self, key)


class MarginalDistribution(Distribution):
    """The marginal distribution of a joint probability space."""

    __slots__ = ()

    def __new__(cls, dist, *rvs):
        from sympy_bela.utilities.iterables import iterable

        if len(rvs) == 1 and iterable(rvs[0]):
            rvs = tuple(rvs[0])
        return _new(cls, dist, *rvs)

    def check(self):
        pass

    @property
    def set(self):
        return _st.dist_set(self)

    @property
    def symbols(self):
        return {rv.pspace.symbol for rv in self.args[1]}

    def pdf(self, *x):
        return _st.dist_call(self, *x)

    def __call__(self, *args):
        return self.pdf(*args)


class SampleJointScipy:
    """Returns the sample from scipy of the given distribution."""

    def __new__(cls, dist, size, seed=None):
        return _st.multi_sample(dist, size, "scipy", seed)


class SampleJointNumpy:
    """Returns the sample from numpy of the given distribution."""

    def __new__(cls, dist, size, seed=None):
        return _st.multi_sample(dist, size, "numpy", seed)


class SampleJointPymc:
    """Returns the sample from pymc of the given distribution."""

    def __new__(cls, dist, size, seed=None):
        return _st.multi_sample(dist, size, "pymc", seed)


_r._register_more(
    {
        c.__name__: c
        for c in (
            JointPSpace,
            JointDistribution,
            JointRandomSymbol,
            MarginalDistribution,
        )
    }
)

for _cls in (MarginalDistribution,):
    _r._native_install(_cls, _cls.__name__)
del _cls

_r._native_install(JointPSpace, "JointPSpace")
