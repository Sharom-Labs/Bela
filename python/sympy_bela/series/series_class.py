"""SymPy's ``sympy.series.series_class``: ``SeriesBase``, the base class
of the series that are expressions."""

from sympy_bela.core.expr import Expr

__all__ = ["SeriesBase"]


class SeriesBase(Expr):
    """The base class of series: ``FourierSeries``, ``FormalPowerSeries``,
    ..."""

    __slots__ = ()

    @property
    def interval(self):
        raise NotImplementedError(f"({self}).interval")

    @property
    def start(self):
        return self.interval.inf

    @property
    def stop(self):
        return self.interval.sup

    @property
    def length(self):
        raise NotImplementedError(f"({self}).length")

    @property
    def variables(self):
        return ()

    def __reduce__(self):
        return (type(self), self.args)
