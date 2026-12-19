"""Renderers for native plots. The engine computes every series (sampling,
poles, jumps, undefined stretches); this module only draws that data with
Matplotlib or Plotly, the optional ``sympy_bela[plot]`` extra."""

import sys
from importlib import import_module
from pathlib import Path

_HINT = "pip install sympy-bela[plot]"
# One palette for both renderers, so an overlay looks the same in each.
_COLORS = (
    "#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd",
    "#8c564b", "#e377c2", "#7f7f7f", "#bcbd22", "#17becf",
)  # fmt: skip
_SURFACES = {"surface"}


def _require(module):
    try:
        return import_module(module)
    except ImportError:
        top = module.split(".")[0]
        raise ImportError(f"plotting needs {top}: {_HINT}") from None


def _rgba(color, alpha):
    r, g, b = (int(color[i : i + 2], 16) for i in (1, 3, 5))
    return f"rgba({r},{g},{b},{alpha})"


class Plot:
    """Plot data computed by the engine: ``e.plot(x, over=(a, b))``.

    What is plotted decides the kind: one variable gives a curve, two a
    surface (``kind="contour"`` or ``"heatmap"``), a ``Vector`` a
    parametric curve, an equation an implicit curve and an inequality a
    shaded region. Curves never join across poles or jumps; undefined
    stretches are gaps, noted in the legend.

    ``p + q`` overlays two plots. ``p.show()`` displays it, ``p.save(path)``
    writes a file (the format follows the extension), and
    ``p.to_matplotlib()`` or ``p.to_plotly()`` return the library's figure
    for styling. Rendering needs the ``sympy_bela[plot]`` extra.

    ``p.series`` holds the data: one dict per overlaid plot, with its
    ``kind``, ``label``, ``expression``, ``variables``, ``over`` and the
    kind's samples (``segments``, ``poles``, ``jumps``, ``holes``,
    ``gaps``, ``view`` and ``notes`` for curves; ``x``, ``y`` and ``z``
    for surfaces; ``x``, ``y`` and a raster of ``cells`` for implicit
    curves and regions: 0 outside, 1 inside, 2 on the curve or edge, 3
    undecided near unbounded values).
    """

    __slots__ = ("series",)

    def __init__(self, series):
        self.series = tuple(series)

    def __add__(self, other):
        if not isinstance(other, Plot):
            return NotImplemented
        return Plot(self.series + other.series)

    def __repr__(self):
        parts = ", ".join(f"{s['kind']} of {_label(s)}" for s in self.series)
        return f"<Plot: {parts}>"

    # Rendering -----------------------------------------------------------

    def to_matplotlib(self):
        """The plot as a ``matplotlib.figure.Figure``."""
        _require("matplotlib")
        from matplotlib.figure import Figure

        fig = Figure()
        _draw_matplotlib(self, fig)
        return fig

    def to_plotly(self):
        """The plot as a ``plotly.graph_objects.Figure``."""
        go = _require("plotly.graph_objects")
        fig = go.Figure()
        _draw_plotly(self, fig, go)
        return fig

    def show(self):
        """Display the plot: inline in marimo or a notebook, else in a
        Matplotlib window."""
        marimo = sys.modules.get("marimo")
        if marimo is not None and marimo.running_in_notebook():
            marimo.output.append(self._display_())
            return
        if _in_ipython_kernel():
            from IPython.display import display

            display(self)
            return
        plt = _require("matplotlib.pyplot")
        fig = plt.figure()
        _draw_matplotlib(self, fig)
        plt.show()

    def save(self, path):
        """Write the plot to ``path``; the extension picks the format
        (``.html`` with Plotly, anything Matplotlib saves otherwise)."""
        path = Path(path)
        if path.suffix.lower() in {".html", ".htm"}:
            self.to_plotly().write_html(str(path))
        else:
            self.to_matplotlib().savefig(str(path))

    def _display_(self):
        # marimo: interactive Plotly when installed, else Matplotlib.
        try:
            return self.to_plotly()
        except ImportError:
            return self.to_matplotlib()

    def _repr_png_(self):
        # IPython: a Matplotlib image.
        from io import BytesIO

        buffer = BytesIO()
        self.to_matplotlib().savefig(buffer, format="png")
        return buffer.getvalue()


def _in_ipython_kernel():
    ipython = sys.modules.get("IPython")
    shell = ipython and ipython.get_ipython()
    return shell is not None and "IPKernelApp" in getattr(shell, "config", {})


def _label(series):
    label = series["label"]
    return str(series["expression"]) if label is None else label


def _legend(series):
    notes = series.get("notes") or []
    text = _label(series)
    return f"{text} ({'; '.join(notes)})" if notes else text


def _is_3d(series):
    if series["kind"] in _SURFACES:
        return True
    segments = series.get("segments") or []
    return series["kind"] == "parametric" and any(len(s) == 3 for s in segments)


def _check_dimensions(plot):
    flags = {_is_3d(s) for s in plot.series}
    if len(flags) > 1:
        raise ValueError("cannot overlay 3-D and 2-D plots in one figure")
    return flags == {True}


def _views(plot):
    views = [s["view"] for s in plot.series if s.get("view") is not None]
    if not views:
        return None
    return min(v[0] for v in views), max(v[1] for v in views)


# Matplotlib ----------------------------------------------------------------


def _draw_matplotlib(plot, fig):
    three = _check_dimensions(plot)
    ax = fig.add_subplot(projection="3d" if three else None)
    handles = []
    for index, s in enumerate(plot.series):
        color = _COLORS[index % len(_COLORS)]
        handle = _MATPLOTLIB[s["kind"]](ax, s, color)
        if handle is not None:
            handles.append(handle)
    view = _views(plot)
    if view is not None and not three:
        ax.set_ylim(*view)
    if handles:
        ax.legend(handles=handles)
    names = [str(v) for v in plot.series[0]["variables"]] if plot.series else []
    if len(names) >= 1 and plot.series[0]["kind"] != "parametric":
        ax.set_xlabel(names[0])
    if len(names) == 2:
        ax.set_ylabel(names[1])
    return fig


def _mpl_curve(ax, s, color):
    from matplotlib.lines import Line2D

    for segment in s["segments"]:
        ax.plot(*segment, color=color)
    if s["kind"] == "curve":
        for x in s["poles"]:
            ax.axvline(x, color="0.6", linestyle=":", linewidth=0.8)
        for x, y in s["holes"]:
            ax.plot([x], [y], "o", markerfacecolor="white", markeredgecolor=color)
    return Line2D([], [], color=color, label=_legend(s))


def _mpl_surface(ax, s, color):
    from matplotlib.patches import Patch

    np = _require("numpy")
    x, y = np.meshgrid(s["x"], s["y"])
    z = np.ma.masked_invalid(np.array(s["z"], dtype=float))
    ax.plot_surface(x, y, z, color=color, alpha=0.8)
    return Patch(color=color, label=_legend(s))


def _mpl_contour(ax, s, color):
    ax.contour(s["x"], s["y"], s["z"])


def _mpl_heatmap(ax, s, color):
    mesh = ax.pcolormesh(s["x"], s["y"], s["z"], shading="auto")
    ax.figure.colorbar(mesh, ax=ax, label=_legend(s))


def _mpl_region(ax, s, color):
    from matplotlib.colors import to_rgb
    from matplotlib.patches import Patch

    np = _require("numpy")
    cells = np.array(s["cells"], dtype=np.uint8)
    rgba = np.zeros(cells.shape + (4,))
    rgba[..., :3] = to_rgb(color)
    alpha = np.array([0.0, 0.35, 1.0, 0.4])
    rgba[..., 3] = alpha[cells]
    (x0, x1), (y0, y1) = s["x"], s["y"]
    ax.imshow(
        rgba,
        origin="lower",
        extent=(x0, x1, y0, y1),
        interpolation="nearest",
        aspect="auto",
    )
    return Patch(color=color, label=_legend(s))


_MATPLOTLIB = {
    "curve": _mpl_curve,
    "parametric": _mpl_curve,
    "surface": _mpl_surface,
    "contour": _mpl_contour,
    "heatmap": _mpl_heatmap,
    "implicit": _mpl_region,
    "region": _mpl_region,
}


# Plotly --------------------------------------------------------------------


def _draw_plotly(plot, fig, go):
    _check_dimensions(plot)
    for index, s in enumerate(plot.series):
        color = _COLORS[index % len(_COLORS)]
        _PLOTLY[s["kind"]](fig, go, s, color)
    view = _views(plot)
    if view is not None:
        fig.update_yaxes(range=list(view))
    return fig


def _joined(segments, k):
    out = []
    for segment in segments:
        if out:
            out.append(None)
        out.extend(segment[k])
    return out


def _plotly_curve(fig, go, s, color):
    segments = s["segments"]
    line = {"color": color}
    name = _legend(s)
    if segments and len(segments[0]) == 3:
        fig.add_trace(
            go.Scatter3d(
                x=_joined(segments, 0),
                y=_joined(segments, 1),
                z=_joined(segments, 2),
                mode="lines",
                line=line,
                name=name,
            )
        )
        return
    fig.add_trace(
        go.Scatter(
            x=_joined(segments, 0),
            y=_joined(segments, 1),
            mode="lines",
            line=line,
            name=name,
            connectgaps=False,
        )
    )
    if s["kind"] == "curve":
        for x in s["poles"]:
            fig.add_vline(x=x, line={"color": "gray", "dash": "dot", "width": 1})
        if s["holes"]:
            fig.add_trace(
                go.Scatter(
                    x=[h[0] for h in s["holes"]],
                    y=[h[1] for h in s["holes"]],
                    mode="markers",
                    marker={"symbol": "circle-open", "color": color, "size": 8},
                    showlegend=False,
                )
            )


def _plotly_surface(fig, go, s, color):
    trace = {"surface": go.Surface, "contour": go.Contour, "heatmap": go.Heatmap}
    fig.add_trace(trace[s["kind"]](x=s["x"], y=s["y"], z=s["z"], name=_legend(s)))


def _plotly_region(fig, go, s, color):
    rows = s["cells"]
    n = len(rows)
    (x0, x1), (y0, y1) = s["x"], s["y"]
    dx, dy = (x1 - x0) / n, (y1 - y0) / n
    z = [[None if c == 0 else c for c in row] for row in rows]
    fig.add_trace(
        go.Heatmap(
            x=[x0 + (i + 0.5) * dx for i in range(n)],
            y=[y0 + (j + 0.5) * dy for j in range(n)],
            z=z,
            zmin=1,
            zmax=3,
            colorscale=[
                [0.0, _rgba(color, 0.35)],
                [0.5, _rgba(color, 1.0)],
                [1.0, _rgba(color, 0.4)],
            ],
            showscale=False,
            name=_legend(s),
            showlegend=True,
        )
    )


_PLOTLY = {
    "curve": _plotly_curve,
    "parametric": _plotly_curve,
    "surface": _plotly_surface,
    "contour": _plotly_surface,
    "heatmap": _plotly_surface,
    "implicit": _plotly_region,
    "region": _plotly_region,
}
