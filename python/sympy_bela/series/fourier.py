"""SymPy's ``sympy.series.fourier``: ``fourier_series``,
``FourierSeries`` and ``FiniteFourierSeries``, computed in Rust
(``bela_series::fourier``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.series as _s
from sympy_bela.series.series_class import SeriesBase

__all__ = ["FiniteFourierSeries", "FourierSeries", "fourier_series"]


class FourierSeries(SeriesBase):
    """A Fourier series: ``FourierSeries(f, (x, a, b), (a0, an, bn))``."""

    __slots__ = ()

    def __new__(cls, *args):
        return _s.seq_raw(cls.__name__, *args)

    @property
    def function(self):
        return self.args[0]

    @property
    def x(self):
        return self.args[1][0]

    @property
    def period(self):
        return (self.args[1][1], self.args[1][2])

    @property
    def a0(self):
        return self.args[2][0]

    @property
    def an(self):
        return self.args[2][1]

    @property
    def bn(self):
        return self.args[2][2]

    @property
    def interval(self):
        return _s.fourier_interval(self)

    @property
    def length(self):
        return _s.fourier_length(self)

    @property
    def L(self):
        return abs(self.period[1] - self.period[0]) / 2

    def term(self, pt):
        """The term of index ``pt``."""
        return _s.fourier_term(self, pt)

    def __iter__(self):
        return _s.seq_iter(self)

    def __getitem__(self, index):
        return _s.fourier_getitem(self, index)

    def __neg__(self):
        return self.scale(-1)

    def __add__(self, other):
        return _s.fourier_add(self, other)

    def __sub__(self, other):
        return self.__add__(-other)


class FiniteFourierSeries(FourierSeries):
    """A Fourier series with finitely many terms."""

    __slots__ = ()

    def __new__(cls, f, limits, exprs):
        return _s.finite_fourier_series_new(f, limits, exprs)


_r._register_more({c.__name__: c for c in (FourierSeries, FiniteFourierSeries)})

_r._native_install(FourierSeries, "FourierSeries")
_r._native_install(FiniteFourierSeries, "FiniteFourierSeries")
fourier_series = _r._native_function("fourier_series", sys.modules[__name__])
finite_check = _r._native_function("finite_check", sys.modules[__name__])
fourier_cos_seq = _r._native_function("fourier_cos_seq", sys.modules[__name__])
fourier_sin_seq = _r._native_function("fourier_sin_seq", sys.modules[__name__])
