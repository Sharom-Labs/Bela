"""SymPy's ``sympy.plotting.backends.matplotlibbackend.matplotlib``."""

from functools import partialmethod as _m

from sympy_bela._sympy_bela.plotting import backends as _b
from sympy_bela._sympy_bela.plotting.backends import _matplotlib_list, _str_or_latex
from sympy_bela.plotting.backends import base_backend

__all__ = ["MatplotlibBackend", "_matplotlib_list", "_str_or_latex"]


class MatplotlibBackend(base_backend.Plot):
    """Draws the data series with matplotlib."""

    def __init__(self, *series, **kwargs):
        super().__init__(*series, **kwargs)
        _b._mpl_init(self, kwargs)

    _create_figure = _m(_b._mpl_create_figure)
    get_segments = staticmethod(_b._mpl_get_segments)
    _process_series = _m(_b._mpl_process_series)
    show = _m(_b._mpl_show)

    def process_series(self):
        self._create_figure()
        self._process_series(self._series, self.ax)

    def save(self, path):
        self.process_series()
        self.fig.savefig(path)

    def close(self):
        self.plt.close(self.fig)
