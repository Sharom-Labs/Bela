"""SymPy's ``sympy.plotting.plot``: the plotting functions (in Rust)."""

from sympy_bela._sympy_bela.plotting.plot import (
    _process_summations,
    check_arguments,
    plot,
    plot3d,
    plot3d_parametric_line,
    plot3d_parametric_surface,
    plot_contour,
    plot_factory,
    plot_parametric,
)
from sympy_bela.plotting.backends.base_backend import Plot, unset_show
from sympy_bela.plotting.backends.matplotlibbackend import (
    MatplotlibBackend,
    _matplotlib_list,
)
from sympy_bela.plotting.backends.textbackend import TextBackend
from sympy_bela.plotting.plotgrid import PlotGrid
from sympy_bela.plotting.series import (
    BaseSeries,
    ContourSeries,
    GenericDataSeries,
    Line2DBaseSeries,
    Line3DBaseSeries,
    LineOver1DRangeSeries,
    List2DSeries,
    Parametric2DLineSeries,
    Parametric3DLineSeries,
    ParametricSurfaceSeries,
    SurfaceBaseSeries,
    SurfaceOver2DRangeSeries,
    centers_of_faces,
    centers_of_segments,
    flat,
)
from sympy_bela.plotting.textplot import textplot
from sympy_bela.plotting.utils import _check_arguments, _plot_sympify

plot_backends = {
    "matplotlib": MatplotlibBackend,
    "text": TextBackend,
}

__all__ = [
    "BaseSeries",
    "ContourSeries",
    "GenericDataSeries",
    "Line2DBaseSeries",
    "Line3DBaseSeries",
    "LineOver1DRangeSeries",
    "List2DSeries",
    "MatplotlibBackend",
    "Parametric2DLineSeries",
    "Parametric3DLineSeries",
    "ParametricSurfaceSeries",
    "Plot",
    "PlotGrid",
    "SurfaceBaseSeries",
    "SurfaceOver2DRangeSeries",
    "TextBackend",
    "_check_arguments",
    "_matplotlib_list",
    "_plot_sympify",
    "_process_summations",
    "centers_of_faces",
    "centers_of_segments",
    "check_arguments",
    "flat",
    "plot",
    "plot3d",
    "plot3d_parametric_line",
    "plot3d_parametric_surface",
    "plot_backends",
    "plot_contour",
    "plot_factory",
    "plot_parametric",
    "textplot",
    "unset_show",
]
