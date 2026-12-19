"""Figures drawn by the matplotlib backend, PlotGrid and the continuum
mechanics ``draw`` methods against SymPy's: the artists each figure holds
(lines, collections, patches, annotations) with their data and styles,
and the axes' limits, scales, labels, spines and aspect."""

import hashlib
import importlib
from functools import cache

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@cache
def plotting_modules():
    matplotlib = pytest.importorskip("matplotlib")
    matplotlib.use("Agg")
    return (
        matplotlib,
        pytest.importorskip("numpy"),
        pytest.importorskip("matplotlib.pyplot"),
    )


def digest(a):
    """Shape, NaN count and a hash of an array's values to 8 decimals."""
    _, np, _ = plotting_modules()
    arr = np.ma.filled(np.ma.asarray(np.array(a, dtype=float)), np.nan)
    nans = int(np.isnan(arr).sum())
    vals = np.round(np.nan_to_num(arr, nan=1e300), 8) + 0.0
    return (arr.shape, nans, hashlib.md5(vals.tobytes()).hexdigest()[:16])


def rnd(v):
    _, np, _ = plotting_modules()
    if isinstance(v, (list, tuple)):
        return tuple(rnd(i) for i in v)
    if isinstance(v, (int, float, np.floating, np.integer)):
        return round(float(v), 8) + 0.0
    return v


def compact(items):
    """Long artist lists (an arch's filler rectangles) as count and hash."""
    if len(items) > 40:
        return (len(items), hashlib.md5(repr(items).encode()).hexdigest()[:16])
    return items


def color(c):
    matplotlib, _, _ = plotting_modules()
    return None if c is None else rnd(tuple(matplotlib.colors.to_rgba_array(c).ravel()))


def axes_data(ax):
    _, np, _ = plotting_modules()

    is3d = ax.name == "3d"
    out = {
        "kind": ax.name,
        "position": rnd(tuple(ax.get_position().bounds)),
        "title": ax.get_title(),
        "xlabel": ax.get_xlabel(),
        "ylabel": ax.get_ylabel(),
        "xlim": rnd(ax.get_xlim()),
        "ylim": rnd(ax.get_ylim()),
        "xscale": ax.get_xscale(),
        "yscale": ax.get_yscale(),
        "aspect": rnd(ax.get_aspect()),
        "axison": ax.axison,
        "autoscale": (ax.get_autoscalex_on(), ax.get_autoscaley_on()),
        "legend": None
        if ax.get_legend() is None
        else [t.get_text() for t in ax.get_legend().get_texts()],
    }
    if is3d:
        out["zlabel"] = ax.get_zlabel()
        out["zlim"] = rnd(ax.get_zlim())
    else:
        out["spines"] = {
            k: (str(s.get_position()), color(s.get_edgecolor()))
            for k, s in ax.spines.items()
        }
    out["lines"] = compact(
        [
            (
                digest(line.get_data_3d() if is3d else line.get_xydata()),
                color(line.get_color()),
                line.get_label(),
                str(line.get_marker()),
                rnd(line.get_markersize()),
                line.get_linestyle(),
                color(line.get_markerfacecolor()),
            )
            for line in ax.get_lines()
        ]
    )
    cols = []
    for c in ax.collections:
        item = [type(c).__name__, len(c.get_paths())]
        arr = c.get_array()
        item.append(None if arr is None else digest(arr))
        if hasattr(c, "get_segments"):
            item.append(digest(np.concatenate([np.ravel(s) for s in c.get_segments()])))
        if hasattr(c, "levels"):
            item.append(rnd(tuple(c.levels)))
        item.append(digest(c.get_facecolor()))
        item.append(c.get_cmap().name if c.get_cmap() is not None else None)
        cols.append(tuple(item))
    out["collections"] = cols
    out["patches"] = compact(
        [
            (
                type(p).__name__,
                digest(p.get_verts()),
                color(p.get_facecolor()),
                color(p.get_edgecolor()),
                p.get_fill(),
            )
            for p in ax.patches
        ]
    )
    out["texts"] = compact(
        [
            (
                t.get_text(),
                rnd(getattr(t, "xy", t.get_position())),
                rnd(t.get_position()),
                getattr(t, "arrow_patch", None) is not None,
                rnd(t.get_fontsize()),
                str(t.get_fontweight()),
            )
            for t in ax.texts
        ]
    )
    return out


def figure_data(fig):
    return {
        "size": rnd(tuple(fig.get_size_inches())),
        "axes": [axes_data(ax) for ax in fig.axes],
    }


def namespace(module):
    importlib.import_module(module.__name__ + ".plotting.plot").unset_show()
    plotting = importlib.import_module(module.__name__ + ".plotting")
    cm = module.__name__ + ".physics.continuum_mechanics"
    ns = {
        name: getattr(module, name) for name in dir(module) if not name.startswith("_")
    }
    ns.update({name: getattr(plotting, name) for name in plotting.__all__})
    ns["Cable"] = importlib.import_module(cm + ".cable").Cable
    ns["Truss"] = importlib.import_module(cm + ".truss").Truss
    ns["Arch"] = importlib.import_module(cm + ".arch").Arch
    ns["Beam"] = importlib.import_module(cm + ".beam").Beam
    ns.update(zip("xyuvt", module.symbols("x y u v t")))
    quantum = module.__name__ + ".physics.quantum"
    ns["g"] = importlib.import_module(quantum + ".gate")
    ns["cp"] = importlib.import_module(quantum + ".circuitplot")
    return ns


def run(module, code):
    _, np, plt = plotting_modules()
    np.random.seed(0)
    ns = namespace(module)
    try:
        exec(code, ns)  # noqa: S102 - the case code
        p = ns["p"]
        if hasattr(p, "process_series"):
            p.process_series()
        fig = p._figure if hasattr(p, "_figure") else p.fig
        try:
            return repr(figure_data(fig))
        finally:
            plt.close(fig)
    except Exception as e:  # noqa: BLE001 - exception parity with SymPy
        return f"ERR {type(e).__name__}: {e}"


CABLE_POINT = """
c = Cable(("A", 0, 10), ("B", 10, 10))
c.apply_load(-1, ('Z', 2, 7.26, 3, 270))
c.apply_load(-1, ('X', 4, 6, 8, 270))
c.solve()
p = c.draw()
"""
CABLE_UDL = """
c = Cable(("A", 0, 40), ("B", 100, 20))
c.apply_load(0, ("X", 850))
c.solve(58.58)
p = c.draw()
"""
TRUSS = """
import math
tr = Truss()
tr.add_node(("A", -4, 0), ("B", 0, 0), ("C", 4, 0), ("D", 8, 0))
tr.add_node(("E", 6, 2/math.sqrt(3)))
tr.add_node(("F", 2, 2*math.sqrt(3)))
tr.add_node(("G", -2, 2/math.sqrt(3)))
tr.add_member(("AB","A","B"), ("BC","B","C"), ("CD","C","D"))
tr.add_member(("AG","A","G"), ("GB","G","B"), ("GF","G","F"))
tr.add_member(("BF","B","F"), ("FC","F","C"), ("CE","C","E"))
tr.add_member(("FE","F","E"), ("DE","D","E"))
tr.apply_support(("A","pinned"), ("D","roller"))
tr.apply_load(("G", 3, 90), ("E", 3, 90), ("F", 2, 90))
p = tr.draw()
"""
TRUSS_VERTICAL = """
tr = Truss()
tr.add_node(("A", 0, 0), ("B", 0, 4), ("C", 3, 0), ("D", 3, 4))
tr.add_member(("AB","A","B"), ("CD","D","C"), ("AC","C","A"), ("BD","B","D"), ("AD","A","D"))
tr.apply_support(("A","pinned"), ("C","roller"))
tr.apply_load(("B", 5, 270), ("D", 2, 0))
p = tr.draw()
"""
TRUSS_SUBS = """
P = Symbol('P')
tr = Truss()
tr.add_node(("A", 0, 0), ("B", P, 0), ("C", P, 2*P))
tr.add_member(("AB","A","B"), ("BC","B","C"), ("CA","C","A"))
tr.apply_support(("A","pinned"), ("B","roller"))
tr.apply_load(("C", 4, 270))
p = tr.draw({P: 3})
"""
ARCH = """
a = Arch((0,0),(40,0),crown_x=20,crown_y=12)
a.apply_load(-1,'C',8,150,angle=270)
a.apply_load(0,'D',start=20,end=40,mag=-4)
a.apply_load(-1,'E',10,t,angle=300)
p = a.draw()
"""
ARCH_MEMBER = """
a = Arch((0,0),(10,1),crown_x=6)
a.apply_load(0,'D',start=2,end=8,mag=3)
a.change_support_type(left_support='roller')
a.add_member(0.5)
p = a.draw()
"""

CASES = [
    "p = plot(sin(x), cos(x), (x, -5, 5), legend=True, title='trig', size=(6, 4), show=False)",
    "p = plot(x**2, (x, 1, 10), xscale='log', yscale='log', xlabel='u', ylabel=y, show=False)",
    "p = plot(sin(x), axis_center='center', margin=0.1, show=False)",
    "p = plot(sin(x), (x, 1, 5), axis_center=(2, 1), axis=False, xlim=(0, 6), ylim=(-2, 2), show=False)",
    "p = plot(x, (x, 2, 5), aspect_ratio=(1, 2), autoscale=False, show=False)",
    "p = plot(sin(x), line_color=1, show=False)",
    "p = plot(sin(x), line_color=lambda a: a, show=False)",
    "p = plot(sin(x), line_color='r', label='$s$', legend=True, show=False)",
    "p = plot_parametric(cos(x), sin(x), (x, 0, 2*pi), show=False)",
    "p = plot_parametric(cos(x), sin(x), line_color=lambda a: a, show=False)",
    "p = plot_parametric(cos(x), sin(x), line_color='g', show=False)",
    "p = plot3d_parametric_line(cos(x), sin(x), x, (x, -5, 5), zlabel='z', show=False)",
    "p = plot3d_parametric_line(cos(x), sin(x), x, line_color='r', show=False)",
    "p = plot3d(x*y, (x, -5, 5), (y, -5, 5), n=10, show=False)",
    "p = plot3d(x*y, (x, -5, 5), (y, -5, 5), n=8, surface_color=lambda a, b: a**2 + b**2, show=False)",
    "p = plot3d(x*y, (x, -5, 5), (y, -5, 5), n=8, surface_color='r', show=False)",
    "p = plot3d_parametric_surface(cos(u + v), sin(u - v), u - v, (u, -5, 5), (v, -5, 5), n=8, show=False)",
    "p = plot3d_parametric_surface(cos(u + v), sin(u - v), u - v, (u, -5, 5), (v, -5, 5), n=8, surface_color=lambda a, b: a*b, show=False)",
    "p = plot_contour(x**2 + y**2, (x, -5, 5), (y, -5, 5), n=12, show=False)",
    "p = plot_implicit(Eq(y, cos(x)), (x, -5, 5), (y, -2, 2), adaptive=False, n=40, show=False)",
    "p = plot_implicit(y > cos(x), (x, -5, 5), (y, -2, 2), adaptive=False, n=40, show=False)",
    "p = plot_implicit(y > x**2, (x, -2, 2), (y, -1, 3), show=False)",
    "p = plot_implicit(((x - 1)**2 + y**2 < 2) ^ ((x + 1)**2 + y**2 < 2), x, y, depth=1, show=False)",
    "p = plot_implicit(Eq(y**2, x**3 - x), line_color='r', show=False)",
    "p = plot(x, show=False, markers=[{'args': [[0, 1], [0, 1]], 'marker': '*', 'linestyle': 'none'}], annotations=[{'text': 'test', 'xy': (0, 0)}], fill={'x': [0, 1, 2, 3], 'y1': [0, 1, 2, 3]}, rectangles=[{'xy': (0, 0), 'width': 5, 'height': 1}])",
    "p1 = plot(x, x**2, (x, -5, 5), show=False)\np2 = plot3d(x*y, (x, -5, 5), (y, -5, 5), n=6, show=False)\np = PlotGrid(2, 1, p1, p2, show=False, size=(5, 8))",
    "p1 = plot(x, show=False)\np2 = plot(x**3, show=False)\np3 = plot_parametric(cos(x), sin(x), show=False)\np = PlotGrid(2, 2, p1, p2, p3, show=False)",
    CABLE_POINT,
    CABLE_UDL,
    TRUSS,
    TRUSS_VERTICAL,
    TRUSS_SUBS,
    ARCH,
    ARCH_MEMBER,
    "b = Beam(8, 200*(10**9), 400*(10**-6))\nb.apply_load(5000, 2, -1)\nR1, R2 = symbols('R1 R2')\nb.apply_load(R1, 0, -1)\nb.apply_load(R2, 8, -1)\nb.apply_load(10000, 4, 0, end=8)\nb.bc_deflection = [(0, 0), (8, 0)]\nb.solve_for_reaction_loads(R1, R2)\np = b.plot_loading_results()",
]


CASES += [
    "p = cp.CircuitPlot(g.CNOT(1, 0), 2, labels=cp.labeller(2))",
    "p = cp.CircuitPlot(g.SWAP(0, 2)*g.H(0)*g.CGate((0,), g.S(1))*g.H(1)*g.CGate((0,), g.T(2))*g.CGate((1,), g.S(2))*g.H(2), 3, labels=cp.labeller(3, 'j'))",
    "p = cp.CircuitPlot(g.CNOT(1, 0)*cp.Mz(1)*g.H(1), 2, labels=['a', 'b'], inits={'a': '0'})",
    "p = cp.CircuitPlot(g.X(0)*cp.Mx(0)*g.CGate((0,), g.Z(1))*g.Y(1), 2, scale=2.0)",
]


@pytest.mark.parametrize("code", CASES)
def test_matplotlib_figure(code, sympy_reference):
    expected = sympy_reference.expected_value(
        ("matplotlib_figures", code), lambda: run(sympy, code)
    )
    assert run(sympy_bela, code) == expected


@pytest.mark.parametrize("code", CASES[:3])
def test_figure_saves(code, tmp_path):
    plotting_modules()
    ns = namespace(sympy_bela)
    exec(code, ns)  # noqa: S102 - the case code
    path = tmp_path / "fig.png"
    ns["p"].save(str(path))
    ns["p"].close()
    assert path.stat().st_size > 0
