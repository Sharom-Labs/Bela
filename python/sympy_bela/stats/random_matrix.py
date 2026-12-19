"""SymPy's ``sympy.stats.random_matrix``: the probability space of a
random matrix."""

import sympy_bela._sympy_bela as _r
from sympy_bela.stats.rv import PSpace, _new, _symbol_converter


class RandomMatrixPSpace(PSpace):
    """The probability space of a random matrix, given by its model."""

    __slots__ = ()

    def __new__(cls, sym, model=None):
        sym = _symbol_converter(sym)
        if model:
            return _new(cls, sym, model)
        return _new(cls, sym)

    @property
    def model(self):
        try:
            return self.args[1]
        except IndexError:
            return None


_r._register_more({"RandomMatrixPSpace": RandomMatrixPSpace})

_r._native_install(RandomMatrixPSpace, "RandomMatrixPSpace")
