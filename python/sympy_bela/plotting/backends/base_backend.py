"""SymPy's ``sympy.plotting.backends.base_backend``: the ``Plot`` base class
(a shell over Rust)."""

from functools import partialmethod as _m

from sympy_bela._sympy_bela.plotting import backends as _b
from sympy_bela._sympy_bela.plotting.backends import (
    _create_generic_data_series,
    unset_show,
)

__all__ = ["Plot", "_create_generic_data_series", "unset_show"]

# Set to False (by ``unset_show``) so that plots don't show in tests.
_show = True


def _generic(name):
    return property(
        lambda self: _b._plot_generic_get(self, name),
        lambda self, v: _b._plot_generic_set(self, name, v),
    )


class Plot:
    """Base class for all backends: a container of data series plus the
    figure options."""

    def __init__(
        self,
        *args,
        title=None,
        xlabel=None,
        ylabel=None,
        zlabel=None,
        aspect_ratio="auto",
        xlim=None,
        ylim=None,
        axis_center="auto",
        axis=True,
        xscale="linear",
        yscale="linear",
        legend=False,
        autoscale=True,
        margin=0,
        annotations=None,
        markers=None,
        rectangles=None,
        fill=None,
        backend="default",
        size=None,
        **kwargs,
    ):
        # The options are read by name from the call's locals.
        _b._plot_init(self, args, locals())

    _backend = property(lambda self: self)
    backend = property(lambda self: type(self))
    __str__ = _m(_b._plot_str)
    __setitem__ = _m(_b._plot_setitem)
    append = _m(_b._plot_append)
    extend = _m(_b._plot_extend)
    markers = _generic("markers")
    annotations = _generic("annotations")
    rectangles = _generic("rectangles")
    fill = _generic("fill")

    def __getitem__(self, index):
        return self._series[index]

    def __delitem__(self, index):
        del self._series[index]

    def show(self):
        raise NotImplementedError

    def save(self, path):
        raise NotImplementedError

    def close(self):
        raise NotImplementedError
