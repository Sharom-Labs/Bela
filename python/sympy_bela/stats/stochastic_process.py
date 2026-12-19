"""SymPy's ``sympy.stats.stochastic_process``: the probability space of a
stochastic process."""

import sympy_bela._sympy_bela as _r
from sympy_bela.stats.rv import ProductDomain, ProductPSpace, _new, _symbol_converter


class StochasticPSpace(ProductPSpace):
    """The probability space of a stochastic process: its symbol, the
    process and the distribution of its values."""

    __slots__ = ()

    def __new__(cls, sym, process, distribution=None):
        sym = _symbol_converter(sym)
        if distribution is None:
            return _new(cls, sym, process)
        return _new(cls, sym, process, distribution)

    @property
    def process(self):
        return self.args[1]

    @property
    def domain(self):
        return ProductDomain(self.process.index_set, self.process.state_space)

    @property
    def symbol(self):
        return self.args[0]

    @property
    def distribution(self):
        return self.args[2]


_r._register_more({"StochasticPSpace": StochasticPSpace})

_r._native_install(StochasticPSpace, "StochasticPSpace")
