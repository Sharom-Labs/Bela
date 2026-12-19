"""``control_plots``' ``*_plot`` functions draw what SymPy's draw: the same
lines, labels and titles on matplotlib's current figure (or the same
``plot_parametric`` plot), compared live with SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome


@pytest.fixture(scope="module")
def plt():
    matplotlib = pytest.importorskip("matplotlib")
    matplotlib.use("Agg")
    return pytest.importorskip("matplotlib.pyplot")


TF = "TransferFunction(s**2 + 1, s**3 + 4*s**2 + 6*s + 4, s)"
CASES = [
    f"pole_zero_plot({TF}, show=False)",
    f"pole_zero_plot({TF}, show=False, grid=False, show_axes=False, pole_color='r')",
    f"step_response_plot({TF}, show=False, upper_limit=2, n=5, adaptive=False)",
    f"impulse_response_plot({TF}, show=False, upper_limit=2, n=5, adaptive=False)",
    f"ramp_response_plot({TF}, slope=2, show=False, upper_limit=2, n=5, adaptive=False, show_axes=True)",
    f"bode_magnitude_plot({TF}, show=False, initial_exp=-1, final_exp=1)",
    f"bode_phase_plot({TF}, show=False, initial_exp=-1, final_exp=1, phase_unit='deg')",
    f"bode_plot({TF}, show=False, initial_exp=-1, final_exp=1)",
    f"nyquist_plot({TF}, show=False)",
    f"nichols_plot({TF}, show=False, color='r')",
    f"ramp_response_plot({TF}, slope=-1, show=False)",
    f"bode_plot({TF}, show=False, freq_unit='Hz', phase_unit='x')",
    "pole_zero_plot(TransferFunction(s, s + exp(-s), s), show=False)",
    "nyquist_plot(TransferFunction(s, s + a, s), show=False)",
]


def describe(r, plt):
    """The drawn figure (or returned Plot) as comparable text."""
    if r is not None and r is not plt:
        s = r._series
        return repr(
            (
                type(r).__name__,
                r.title,
                r.xlabel,
                r.ylabel,
                r.size,
                [(type(x).__name__, str(x.expr), x.line_color) for x in s],
            )
        )
    out = []
    for ax in plt.gcf().axes:
        lines = [
            (
                [round(float(v), 6) for v in ln.get_xdata()][:8],
                [round(float(v), 6) for v in ln.get_ydata()][:8],
                ln.get_color(),
                ln.get_marker(),
                ln.get_markersize(),
            )
            for ln in ax.get_lines()
        ]
        out.append(
            (
                ax.get_title(),
                ax.get_xlabel(),
                ax.get_ylabel(),
                ax.get_xscale(),
                lines,
            )
        )
    return repr((r is plt, out))


def run(M, src, plt):
    cp = importlib.import_module(f"{M.__name__}.physics.control.control_plots")
    lti = importlib.import_module(f"{M.__name__}.physics.control.lti")
    ns = dict(vars(cp))
    ns.update(
        TransferFunction=lti.TransferFunction,
        s=M.Symbol("s"),
        a=M.Symbol("a"),
        exp=M.exp,
    )
    plt.close("all")
    try:
        return describe(eval(src, ns), plt)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    finally:
        plt.close("all")


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference, plt):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src, plt))
    assert run(sympy_bela, src, plt) == expected
