"""SymPy's ``sympy.stats.rv``: random symbols, probability spaces, domains,
distributions and the queries on them (``P``, ``E``, ``density``, ...).
The objects and the computations are in Rust (``bela_stats``);
the classes bind their methods to it."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import Basic, S
from sympy_bela.core import sympify as _sympify
from sympy_bela.core.expr import Expr
from sympy_bela.core.symbol import Symbol
from sympy_bela.matrices.expressions.matexpr import MatrixSymbol

__all__ = [
    "ConditionalDomain",
    "Density",
    "Distribution",
    "IndependentProductPSpace",
    "MatrixDomain",
    "NamedArgsMixin",
    "PSpace",
    "ProductDomain",
    "ProductPSpace",
    "RandomDomain",
    "RandomIndexedSymbol",
    "RandomMatrixSymbol",
    "RandomSymbol",
    "SingleDomain",
    "SinglePSpace",
    "cdf",
    "characteristic_function",
    "density",
    "dependent",
    "expectation",
    "given",
    "independent",
    "is_random",
    "moment_generating_function",
    "probability",
    "pspace",
    "pspace_independent",
    "quantile",
    "random_symbols",
    "rs_swap",
    "rv_subs",
    "sample",
    "sample_iter",
    "sample_stochastic_process",
    "sampling_E",
    "sampling_P",
    "sampling_density",
    "sumsets",
    "where",
]

x = Symbol("x")


def _new(cls, *args):
    return _st.new(cls.__name__, *args)


def _symbol_converter(sym):
    """Casts the parameter to Symbol if it is 'str' otherwise no operation
    is performed on it."""
    if isinstance(sym, str):
        sym = Symbol(sym)
    if not isinstance(sym, Symbol):
        raise TypeError(f"{sym} is neither a Symbol nor a string")
    return sym


def _value_check(condition, message):
    """Raise a ValueError with message if condition is False, else return
    True if all conditions were True, else False."""
    from sympy_bela.core.logic import fuzzy_and
    from sympy_bela.utilities.iterables import iterable

    if not iterable(condition):
        condition = [condition]
    truth = fuzzy_and(condition)
    if truth == False:
        raise ValueError(message)
    return truth == True


is_random = _r._native_function("is_random", sys.modules[__name__])


# -- domains -----------------------------------------------------------------


class RandomDomain(Basic):
    """A set of variables and the values which they can take."""

    __slots__ = ()
    is_ProductDomain = False
    is_Finite = False
    is_Continuous = False
    is_Discrete = False

    def __new__(cls, symbols, *args):
        from sympy_bela.sets.sets import FiniteSet

        return _new(cls, FiniteSet(*symbols), *args)

    @property
    def symbols(self):
        return _st.domain_symbols(self)

    @property
    def set(self):
        return _st.domain_set(self)

    def __contains__(self, other):
        raise NotImplementedError()

    def compute_expectation(self, expr):
        raise NotImplementedError()


class SingleDomain(RandomDomain):
    """A single variable and its domain."""

    __slots__ = ()

    def __new__(cls, symbol, set):
        return _new(cls, symbol, set)

    @property
    def symbol(self):
        return self.args[0]

    def __contains__(self, other):
        if len(other) != 1:
            return False
        sym, val = next(iter(other))
        return self.symbol == sym and val in self.set


class MatrixDomain(RandomDomain):
    """A Random Matrix variable and its domain."""

    __slots__ = ()

    def __new__(cls, symbol, set):
        return _new(cls, _symbol_converter(symbol), set)

    @property
    def symbol(self):
        return self.args[0]


class ConditionalDomain(RandomDomain):
    """A RandomDomain with an attached condition."""

    __slots__ = ()

    def __new__(cls, fulldomain, condition):
        return _new(cls, fulldomain, condition)

    @property
    def fulldomain(self):
        return self.args[0]

    @property
    def condition(self):
        return self.args[1]


class ProductDomain(RandomDomain):
    """A domain resulting from the merger of two independent domains."""

    __slots__ = ()
    is_ProductDomain = True

    def __new__(cls, *domains):
        return _new(cls, *domains)

    @property
    def sym_domain_dict(self):
        return {symbol: domain for domain in self.domains for symbol in domain.symbols}

    @property
    def domains(self):
        return self.args

    def __contains__(self, other):
        for domain in self.domains:
            elem = frozenset(
                [
                    item
                    for item in other
                    if _sympify(domain.symbols.contains(item[0])) is S.true
                ]
            )
            if elem not in domain:
                return False
        return True


# -- probability spaces ------------------------------------------------------


class PSpace(Basic):
    """A Probability Space."""

    __slots__ = ()
    is_Finite: bool | None = None
    is_Continuous: bool | None = None
    is_Discrete: bool | None = None

    def __new__(cls, *args):
        return _new(cls, *args)

    @property
    def domain(self):
        return _st.pspace_domain(self)

    @property
    def density(self):
        return self.args[1]

    @property
    def values(self):
        return frozenset(_st.pspace_values(self))

    @property
    def symbols(self):
        return _st.pspace_symbols(self)

    def where(self, condition):
        return _st.pspace_where(self, condition)

    def compute_density(self, expr, **kwargs):
        return _st.pspace_compute_density(self, expr)

    def sample(self, size=(), library="scipy", seed=None):
        raise NotImplementedError()

    def probability(self, condition, **kwargs):
        return _st.pspace_probability(self, condition)

    def compute_expectation(self, expr, rvs=None, evaluate=False, **kwargs):
        return _st.pspace_compute_expectation(self, expr, rvs, evaluate)


class SinglePSpace(PSpace):
    """The probabilities of a set of random events attributed to a single
    variable/symbol."""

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
    def distribution(self):
        return self.args[1]

    @property
    def pdf(self):
        return _st.pspace_pdf(self)


class RandomSymbol(Expr):
    """A random symbol: a symbol of a probability space in an expression."""

    __slots__ = ()
    is_finite = True
    is_symbol = True
    is_Atom = True
    _diff_wrt = True

    def __new__(cls, symbol, pspace=None):
        if pspace is None:
            pspace = PSpace()
        symbol = _symbol_converter(symbol)
        if not isinstance(pspace, PSpace):
            raise TypeError("pspace variable should be of type PSpace")
        return _new(cls, symbol, pspace)

    pspace = property(lambda self: self.args[1])
    symbol = property(lambda self: self.args[0])
    name = property(lambda self: self.symbol.name)

    @property
    def free_symbols(self):
        return {self}


class RandomIndexedSymbol(RandomSymbol):
    __slots__ = ()

    def __new__(cls, idx_obj, pspace=None):
        if pspace is None:
            pspace = PSpace()
        return _new(cls, idx_obj, pspace)

    symbol = property(lambda self: self.args[0])
    name = property(lambda self: str(self.args[0]))

    @property
    def key(self):
        return _st.ris_key(self)

    @property
    def free_symbols(self):
        return set(_r.free_symbols(self))

    @property
    def pspace(self):
        return self.args[1]


class RandomMatrixSymbol(RandomSymbol, MatrixSymbol):
    __slots__ = ()

    def __new__(cls, symbol, n, m, pspace=None):
        n, m = _sympify(n), _sympify(m)
        symbol = _symbol_converter(symbol)
        if pspace is None:
            pspace = PSpace()
        return _new(cls, symbol, n, m, pspace)

    symbol = property(lambda self: self.args[0])
    pspace = property(lambda self: self.args[3])


class ProductPSpace(PSpace):
    """Abstract class for probability spaces with multiple random
    variables."""

    __slots__ = ()


class IndependentProductPSpace(ProductPSpace):
    """A probability space resulting from the merger of two independent
    probability spaces."""

    __slots__ = ()

    def __new__(cls, *spaces):
        return _new(cls, *spaces)

    @property
    def pdf(self):
        return _st.pspace_pdf(self)

    @property
    def rs_space_dict(self):
        return {value: space for space in self.spaces for value in space.values}

    @property
    def spaces(self):
        from sympy_bela.sets.sets import FiniteSet

        return FiniteSet(*self.args)

    @property
    def density(self):
        raise NotImplementedError("Density not available for ProductSpaces")

    def sample(self, size=(), library="scipy", seed=None):
        return {
            k: v
            for space in self.spaces
            for k, v in space.sample(size=size, library=library, seed=seed).items()
        }

    def compute_cdf(self, expr, **kwargs):
        raise ValueError("CDF not well defined on multivariate expressions")

    def conditional_space(self, condition, normalize=True, **kwargs):
        return _st.pspace_conditional_space(self, condition)


# -- the queries ---------------------------------------------------------------


random_symbols = _r._native_function("random_symbols", sys.modules[__name__])


pspace = _r._native_function("pspace", sys.modules[__name__])


def sumsets(sets):
    """Union of sets."""
    return frozenset().union(*sets)


given = _r._native_function("given", sys.modules[__name__])


expectation = _r._native_function("expectation", sys.modules[__name__])
probability = _r._native_function("probability", sys.modules[__name__])


# The sampled queries (`numsamples=`) of the native `expectation`,
# `probability` and `density`: SymPy's sampling draws in Python.
def _sampled_expectation(expr, condition, numsamples, evaluate, **kwargs):
    from sympy_bela.stats.symbolic_probability import Expectation

    kwargs["numsamples"] = numsamples
    if evaluate:
        return Expectation(expr, condition).doit(**kwargs)
    return Expectation(expr, condition)


def _sampled_probability(condition, given_condition, numsamples, evaluate, **kwargs):
    from sympy_bela.stats.symbolic_probability import Probability

    kwargs["numsamples"] = numsamples
    if evaluate:
        return Probability(condition, given_condition).doit(**kwargs)
    return Probability(condition, given_condition)


def _sampled_density(expr, condition, numsamples, **kwargs):
    return sampling_density(expr, condition, numsamples=numsamples, **kwargs)


class Density(Basic):
    """The unevaluated density of a random expression."""

    __slots__ = ()

    def __new__(cls, expr, condition=None):
        if condition is None:
            return _new(cls, expr)
        return _new(cls, expr, condition)

    expr = property(lambda self: self.args[0])

    @property
    def condition(self):
        if len(self.args) > 1:
            return self.args[1]
        return None

    def doit(self, evaluate=True, **kwargs):
        return density(self.expr, self.condition, evaluate)


density = _r._native_function("density", sys.modules[__name__])


cdf = _r._native_function("cdf", sys.modules[__name__])


characteristic_function = _r._native_function(
    "characteristic_function", sys.modules[__name__]
)


moment_generating_function = _r._native_function(
    "moment_generating_function", sys.modules[__name__]
)


where = _r._native_function("where", sys.modules[__name__])


quantile = _r._native_function("quantile", sys.modules[__name__])


def sample(
    expr, condition=None, size=(), library="scipy", numsamples=1, seed=None, **kwargs
):
    """A realization of the random expression."""
    return _st.sample(expr, condition, size, library, numsamples, seed, kwargs)


def sample_iter(
    expr,
    condition=None,
    size=(),
    library="scipy",
    numsamples=S.Infinity,
    seed=None,
    **kwargs,
):
    """An iterator of realizations of the expression given a condition."""
    return _st.sample_iter(expr, condition, size, library, numsamples, seed, kwargs)


def sample_iter_lambdify(
    expr, condition=None, size=(), numsamples=S.Infinity, seed=None, **kwargs
):
    return sample_iter(
        expr, condition=condition, size=size, numsamples=numsamples, seed=seed, **kwargs
    )


def sample_iter_subs(
    expr, condition=None, size=(), numsamples=S.Infinity, seed=None, **kwargs
):
    return sample_iter(
        expr, condition=condition, size=size, numsamples=numsamples, seed=seed, **kwargs
    )


def sampling_P(
    condition,
    given_condition=None,
    library="scipy",
    numsamples=1,
    evalf=True,
    seed=None,
    **kwargs,
):
    """Sampling version of P."""
    return _st.sampling_p(
        condition, given_condition, library, numsamples, evalf, seed, kwargs
    )


def sampling_E(
    expr,
    given_condition=None,
    library="scipy",
    numsamples=1,
    evalf=True,
    seed=None,
    **kwargs,
):
    """Sampling version of E."""
    return _st.sampling_e(
        expr, given_condition, library, numsamples, evalf, seed, kwargs
    )


def sampling_density(
    expr, given_condition=None, library="scipy", numsamples=1, seed=None, **kwargs
):
    """Sampling version of density."""
    return _st.sampling_density(
        expr, given_condition, library, numsamples, seed, kwargs
    )


dependent = _r._native_function("dependent", sys.modules[__name__])


independent = _r._native_function("independent", sys.modules[__name__])


class NamedArgsMixin:
    _argnames: tuple[str, ...] = ()

    def __getattr__(self, attr):
        try:
            return self.args[self._argnames.index(attr)]
        except ValueError:
            raise AttributeError(
                f"'{type(self).__name__}' object has no attribute '{attr}'"
            ) from None


class Distribution(Basic):
    __slots__ = ()

    def __new__(cls, *args):
        return _new(cls, *args)

    def sample(self, size=(), library="scipy", seed=None):
        """A random realization from the distribution."""
        return _st.dist_sample(self, size, library, seed)


def sample_stochastic_process(process):
    """Samples from a stochastic process."""
    from sympy_bela.stats.stochastic_process_types import StochasticProcess

    if not isinstance(process, StochasticProcess):
        raise ValueError("Process must be an instance of Stochastic Process")  # noqa: TRY004
    return process.sample()


_r._register_more(
    {
        c.__name__: c
        for c in (
            RandomDomain,
            SingleDomain,
            MatrixDomain,
            ConditionalDomain,
            ProductDomain,
            PSpace,
            SinglePSpace,
            RandomSymbol,
            RandomIndexedSymbol,
            RandomMatrixSymbol,
            ProductPSpace,
            IndependentProductPSpace,
            Density,
            Distribution,
        )
    }
)

# Shared method shapes; class and inherited-member identity stay in the adapters.
for _cls in (
    ConditionalDomain,
    ProductDomain,
):
    _r._native_install(_cls, _cls.__name__)
del _cls

for _cls in (IndependentProductPSpace,):
    _r._native_install(_cls, _cls.__name__)
del _cls

for _cls in (IndependentProductPSpace,):
    _r._native_install(_cls, _cls.__name__)
del _cls


rs_swap = _r._native_function("rs_swap", sys.modules[__name__])


pspace_independent = _r._native_function("pspace_independent", sys.modules[__name__])
rv_subs = _r._native_function("rv_subs", sys.modules[__name__])
