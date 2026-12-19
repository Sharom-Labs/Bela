"""SymPy's ``sympy.plotting`` (computations in Rust)."""

from .plot import (
    PlotGrid,
    plot,
    plot3d,
    plot3d_parametric_line,
    plot3d_parametric_surface,
    plot_backends,
    plot_contour,
    plot_parametric,
)
from .plot_implicit import plot_implicit
from .pygletplot import PygletPlot
from .textplot import textplot

__all__ = [
    "PlotGrid",
    "PygletPlot",
    "plot",
    "plot3d",
    "plot3d_parametric_line",
    "plot3d_parametric_surface",
    "plot_backends",
    "plot_contour",
    "plot_implicit",
    "plot_parametric",
    "textplot",
]
