"""SymPy's ``sympy.plotting.plotgrid``: a grid of plots (matplotlib)."""

from functools import partialmethod as _m

from sympy_bela._sympy_bela.plotting import backends as _b

__all__ = ["PlotGrid"]


class PlotGrid:
    """A grid of plots, drawn with matplotlib."""

    def __init__(self, nrows, ncolumns, *args, show=True, size=None, **kwargs):
        _b._grid_init(self, nrows, ncolumns, args, show, size)

    @property
    def fig(self):
        if not self._fig:
            self._create_figure()
        return self._fig

    _backend = property(lambda self: self)
    _create_figure = _m(_b._grid_create_figure)
    show = _m(_b._grid_show)
    __str__ = _m(_b._grid_str)

    def close(self):
        self.matplotlib.pyplot.close(self.fig)

    def save(self, path):
        self.fig.savefig(path)
