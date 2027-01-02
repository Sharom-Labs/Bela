"""SymPy's ``sympy.stats.stochastic_process_types``: stochastic processes
(Markov chains, Bernoulli, Poisson, Wiener and gamma processes). The
objects are bela expressions built in Rust (``bela_stats``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st

# Installs the class of the probability spaces that the processes have.
import sympy_bela.stats.stochastic_process  # noqa: F401
from sympy_bela.core import Basic, S, Symbol
from sympy_bela.core import sympify as _sympify
from sympy_bela.logic.boolalg import Boolean
from sympy_bela.sets.sets import FiniteSet, Interval, Set
from sympy_bela.stats.rv import (
    Density,
    _new,
    _symbol_converter,
)

__all__ = [
    "BernoulliProcess",
    "ContinuousMarkovChain",
    "DiscreteMarkovChain",
    "DiscreteTimeStochasticProcess",
    "GammaProcess",
    "GeneratorMatrixOf",
    "PoissonProcess",
    "StochasticProcess",
    "StochasticStateSpaceOf",
    "TransitionMatrixOf",
    "WienerProcess",
]


def _set_converter(itr):
    """A list, tuple or set as a FiniteSet."""
    if isinstance(itr, (list, tuple, set)):
        itr = FiniteSet(*itr)
    if not isinstance(itr, Set):
        raise TypeError(f"{itr} is not an instance of list/tuple/set.")
    return itr


def _state_converter(itr):
    """A state space as a Tuple (a Range stays when it can't be listed)."""
    from sympy_bela.core.containers import Tuple
    from sympy_bela.sets.fancysets import Range

    conv = lambda i: _sympify(i) if isinstance(i, str) else i
    if isinstance(itr, (Tuple, set, FiniteSet)):
        return Tuple(*(conv(i) for i in itr))
    if isinstance(itr, (list, tuple)):
        if len(set(itr)) != len(itr):
            raise ValueError("The state space must have unique elements.")
        return Tuple(*(conv(i) for i in itr))
    if isinstance(itr, Range):
        return itr
    raise TypeError(
        f"{itr} is not an instance of list/tuple/set/Range/Tuple/FiniteSet."
    )


def _matrix(m):
    from sympy_bela.matrices.matrixbase import MatrixBase

    if isinstance(m, MatrixBase) and not isinstance(m, Basic):
        return _sympify(m)
    return m


class StochasticProcess(Basic):
    """The base class of the stochastic processes."""

    __slots__ = ()
    index_set = S.Reals

    def __new__(cls, sym, state_space=S.Reals, **kwargs):
        sym = _symbol_converter(sym)
        state_space = _set_converter(state_space)
        return _new(cls, sym, state_space)

    @property
    def symbol(self):
        return self.args[0]

    @property
    def state_space(self):
        s = self.args[1]
        if not isinstance(s, Set):
            return FiniteSet(*s)
        return s

    def density(self, x):
        return Density()

    def __call__(self, time):
        return _st.process_at(self, time, True)

    def __getitem__(self, time):
        return _st.process_at(self, time, False)

    def probability(self, condition, given_condition=None, evaluate=True, **kwargs):
        return _st.process_probability(self, condition, given_condition, evaluate)

    def expectation(self, condition, given_condition=None, evaluate=True, **kwargs):
        return _st.process_expectation(self, condition, given_condition, evaluate)

    def sample(self):
        raise NotImplementedError("Abstract method for sampling queries.")


class DiscreteTimeStochasticProcess(StochasticProcess):
    """A stochastic process indexed by the natural numbers."""

    __slots__ = ()
    index_set = S.Naturals0


class ContinuousTimeStochasticProcess(StochasticProcess):
    """A stochastic process indexed by a continuous time."""

    __slots__ = ()
    index_set = S.Reals


class TransitionMatrixOf(Boolean):
    """Assumes that the matrix is the transition matrix of the process."""

    __slots__ = ()

    def __new__(cls, process, matrix):
        return _new(cls, process, _matrix(matrix))

    process = property(lambda self: self.args[0])
    matrix = property(lambda self: self.args[1])


class GeneratorMatrixOf(TransitionMatrixOf):
    """Assumes that the matrix is the generator matrix of the process."""

    __slots__ = ()


class StochasticStateSpaceOf(Boolean):
    __slots__ = ()

    def __new__(cls, process, state_space):
        return _new(cls, process, _state_converter(state_space))

    process = property(lambda self: self.args[0])
    state_index = property(lambda self: self.args[1])


class MarkovProcess(StochasticProcess):
    """The base class of the Markov chains."""

    __slots__ = ()

    @property
    def number_of_states(self):
        return _sympify(self.args[2].shape[0])

    @property
    def _state_index(self):
        return self.args[1]


class _MarkovChain:
    @property
    def index_of(self):
        return _st.markov_index_of(self)


class DiscreteMarkovChain(DiscreteTimeStochasticProcess, MarkovProcess):
    """A discrete Markov chain, its transition matrix ``trans_probs``."""

    __slots__ = ()
    index_set = S.Naturals0

    def __new__(cls, sym, state_space=None, trans_probs=None):
        ss = None if state_space is None else _state_converter(state_space)
        tp = None if trans_probs is None else _matrix(trans_probs)
        return _st.markov_new(cls.__name__, _symbol_converter(sym), ss, tp)

    index_of = _MarkovChain.index_of

    @property
    def transition_probabilities(self):
        return self.args[2]

    def sample(self):
        yield from _st.markov_sample(self)

    limiting_distribution = property(lambda self: self.fixed_row_vector())


class ContinuousMarkovChain(ContinuousTimeStochasticProcess, MarkovProcess):
    """A continuous Markov chain, its generator matrix ``gen_mat``."""

    __slots__ = ()
    index_set = S.Reals

    def __new__(cls, sym, state_space=None, gen_mat=None):
        ss = None if state_space is None else _state_converter(state_space)
        gm = None if gen_mat is None else _matrix(gen_mat)
        return _st.markov_new(cls.__name__, _symbol_converter(sym), ss, gm)

    index_of = _MarkovChain.index_of

    @property
    def generator_matrix(self):
        return self.args[2]


class BernoulliProcess(DiscreteTimeStochasticProcess):
    """A Bernoulli process of success probability ``p``."""

    __slots__ = ()
    index_set = S.Naturals0

    def __new__(cls, sym, p, success=1, failure=0):
        sym = _symbol_converter(sym)
        success = Symbol(success) if isinstance(success, str) else _sympify(success)
        failure = Symbol(failure) if isinstance(failure, str) else _sympify(failure)
        return _new(cls, sym, _sympify(p), success, failure)

    @property
    def p(self):
        return self.args[1]

    @property
    def success(self):
        return self.args[2]

    @property
    def failure(self):
        return self.args[3]

    @property
    def state_space(self):
        return _set_converter([self.success, self.failure])


class CountingProcess(ContinuousTimeStochasticProcess):
    """A counting process: non-negative integer values in continuous
    time."""

    __slots__ = ()
    index_set = Interval(0, S.Infinity)

    @property
    def symbol(self):
        return self.args[0]


class PoissonProcess(CountingProcess):
    """A Poisson process of rate ``lamda``."""

    __slots__ = ()

    def __new__(cls, sym, lamda):
        return _new(
            cls,
            sym if not isinstance(sym, str) else _symbol_converter(sym),
            _sympify(lamda),
        )

    @property
    def lamda(self):
        return self.args[1]

    @property
    def state_space(self):
        return S.Naturals0

    def __add__(self, other):
        if not isinstance(other, PoissonProcess):
            raise ValueError("Only instances of Poisson Process can be merged")  # noqa: TRY004
        from sympy_bela.core.symbol import Dummy

        return PoissonProcess(
            Dummy(self.symbol.name + other.symbol.name), self.lamda + other.lamda
        )


class WienerProcess(CountingProcess):
    """A Wiener process (Brownian motion)."""

    __slots__ = ()

    def __new__(cls, sym):
        return _new(cls, _symbol_converter(sym))

    @property
    def state_space(self):
        return S.Reals


class GammaProcess(CountingProcess):
    """A gamma process of parameters ``lamda`` and ``gamma``."""

    __slots__ = ()

    def __new__(cls, sym, lamda, gamma):
        s = sym if not isinstance(sym, str) else _symbol_converter(sym)
        return _new(cls, s, _sympify(lamda), _sympify(gamma))

    @property
    def lamda(self):
        return self.args[1]

    @property
    def gamma(self):
        return self.args[2]

    @property
    def state_space(self):
        return Interval(0, S.Infinity)


_r._register_more(
    {
        c.__name__: c
        for c in (
            StochasticProcess,
            DiscreteTimeStochasticProcess,
            ContinuousTimeStochasticProcess,
            TransitionMatrixOf,
            GeneratorMatrixOf,
            StochasticStateSpaceOf,
            MarkovProcess,
            DiscreteMarkovChain,
            ContinuousMarkovChain,
            BernoulliProcess,
            CountingProcess,
            PoissonProcess,
            WienerProcess,
            GammaProcess,
        )
    }
)

# Algorithms are shared with the standalone C adapter.
for _cls in (
    StochasticProcess,
    MarkovProcess,
    CountingProcess,
    DiscreteMarkovChain,
    ContinuousMarkovChain,
    BernoulliProcess,
    PoissonProcess,
    WienerProcess,
    GammaProcess,
):
    _r._native_install(_cls, _cls.__name__)
del _cls
