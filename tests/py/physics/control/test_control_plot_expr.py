"""Exact Nyquist/Nichols forms and source polynomial-root dispatch."""

import importlib

import pytest

from tests.py.physics.control.test_control_mimo import compare


@pytest.mark.parametrize("method", ["nyquist_plot_expr", "nichols_plot_expr"])
@pytest.mark.parametrize(
    "kind",
    [
        "first",
        "oscillator",
        "negative",
        "zero",
        "constant",
        "complex",
        "symbolic",
        "series",
        "parallel",
    ],
)
def test_forms(method, kind):
    def operation(m, c, s, t, a, b):
        p = importlib.import_module(m.__name__ + ".physics.control.control_plots")
        one = c.TransferFunction(1, s + 1, s)
        two = c.TransferFunction(s, s * s + 2 * s + 10, s)
        system = {
            "first": lambda: one,
            "oscillator": lambda: two,
            "negative": lambda: -one,
            "zero": lambda: c.TransferFunction(0, 1, s),
            "constant": lambda: c.TransferFunction(1, 1, s),
            "complex": lambda: c.TransferFunction(m.I, s + m.I, s),
            "symbolic": lambda: c.TransferFunction(t, s + 1, s),
            "series": lambda: c.Series(one, two),
            "parallel": lambda: c.Parallel(one, two),
        }[kind]()
        x, y, w = getattr(p, method)(system)
        target = m.Symbol("w", real=True)
        return (
            x.xreplace({w: target}),
            y.xreplace({w: target}),
            isinstance(w, m.Dummy),
            w.is_real,
        )

    compare(operation)


@pytest.mark.parametrize("poly", ["quadratic", "repeated", "cubic", "float", "complex"])
def test_root_data(poly):
    def operation(m, c, s, t, a, b):
        p = importlib.import_module(m.__name__ + ".physics.control.control_plots")
        den = {
            "quadratic": s * s + 1,
            "repeated": (s - 1) ** 3,
            "cubic": s**3 - 1,
            "float": s * s + m.Float("0.5") * s + 2,
            "complex": s * s + (2 + m.I) * s + 10,
        }[poly]
        h = c.TransferFunction(s + 1, den, s)
        return p.pole_zero_numerical_data(h)

    compare(operation)


@pytest.mark.parametrize(
    "kind", ["matrix", "expression", "extra_symbol", "delay", "both", "state_space"]
)
def test_validation(kind):
    def operation(m, c, s, t, a, b):
        p = importlib.import_module(m.__name__ + ".physics.control.control_plots")
        h = {
            "matrix": lambda: a,
            "expression": lambda: s,
            "extra_symbol": lambda: c.TransferFunction(t, s + 1, s),
            "delay": lambda: c.TransferFunction(m.exp(s), s + 1, s),
            "both": lambda: c.TransferFunction(t * m.exp(s), s + 1, s),
            "state_space": lambda: c.StateSpace(),
        }[kind]()
        return p.pole_zero_numerical_data(h)

    compare(operation)


def _rounded(xy):
    return tuple(tuple(round(float(v), 8) for v in seq) for seq in xy)


@pytest.mark.parametrize("kind", ["step", "impulse", "ramp"])
@pytest.mark.parametrize("system", ["oscillator", "float", "integrator", "series"])
def test_response_data(kind, system):
    def operation(m, c, s, t, a, b):
        p = importlib.import_module(m.__name__ + ".physics.control.control_plots")
        h = {
            "oscillator": lambda: c.TransferFunction(5, s**2 + 2 * s + 10, s),
            "float": lambda: c.TransferFunction(1, s**2 + m.Float("0.5") * s + 2, s),
            "integrator": lambda: c.TransferFunction(10, s**3, s),
            "series": lambda: c.Series(
                c.TransferFunction(10, s**3, s), c.TransferFunction(1, s - 5, s)
            ),
        }[system]()
        f = getattr(p, f"{kind}_response_numerical_data")
        extra = {"slope": m.Rational(3, 2)} if kind == "ramp" else {}
        return _rounded(f(h, adaptive=False, n=7, **extra))

    compare(operation)


@pytest.mark.parametrize(
    "which", ["magnitude", "phase", "phase_deg", "hz", "no_unwrap"]
)
def test_bode_data(which):
    def operation(m, c, s, t, a, b):
        p = importlib.import_module(m.__name__ + ".physics.control.control_plots")
        h = c.TransferFunction(s, s**3 - 1, s)
        if which == "magnitude":
            xy = p.bode_magnitude_numerical_data(h, adaptive=False, n=9)
        else:
            kw = {
                "phase": {},
                "phase_deg": {"phase_unit": "deg"},
                "hz": {"freq_unit": "Hz"},
                "no_unwrap": {"phase_unwrap": False},
            }[which]
            xy = p.bode_phase_numerical_data(h, adaptive=False, n=9, **kw)
        return type(xy).__name__, _rounded(xy)

    compare(operation)


@pytest.mark.parametrize(
    "call",
    [
        "step_response_numerical_data(h, lower_limit=-1)",
        "impulse_response_numerical_data(a)",
        "ramp_response_numerical_data(h, slope=-1)",
        "ramp_response_numerical_data(h, slope=-1, lower_limit=-1)",
        "step_response_numerical_data(c.TransferFunction(t, s + 1, s))",
        "bode_magnitude_numerical_data(h, freq_unit='hz')",
        "bode_phase_numerical_data(h, phase_unit='degree')",
        "bode_phase_numerical_data(a, phase_unit='degree')",
        "bode_magnitude_numerical_data(h, xscale='linear')",
    ],
)
def test_data_validation(call):
    def operation(m, c, s, t, a, b):
        p = importlib.import_module(m.__name__ + ".physics.control.control_plots")
        h = c.TransferFunction(1, s + 1, s)
        return eval("p." + call, {"p": p, "h": h, "a": a, "c": c, "s": s, "t": t})

    compare(operation)


def test_bode_phase_data_unwraps_and_rejects_duplicate_xscale(monkeypatch):
    import sympy_bela.sympy as s
    import sympy_bela.sympy.plotting.series as plotting
    from sympy_bela.sympy.physics.control import control_plots, lti

    calls = []
    y = [0.0, 7.0]

    class Sampler:
        def __init__(self, expr, domain, **kwargs):
            calls.append((expr, domain, kwargs))

        def get_points(self):
            return ([1.0, 10.0], y)

    monkeypatch.setattr(plotting, "LineOver1DRangeSeries", Sampler)
    p = s.Symbol("s")
    f = lti.TransferFunction(1, p + 1, p)
    x, result = control_plots.bode_phase_numerical_data(f, 0, 1)
    assert x == [1.0, 10.0]
    assert result is y
    assert abs(y[1] - (7.0 - 2.0 * float(s.pi))) < 1e-12
    assert calls[0][1][1:] == (1, 10)
    assert calls[0][2]["xscale"] == "log"
    with pytest.raises(TypeError, match="multiple values.*xscale"):
        control_plots.bode_magnitude_numerical_data(f, xscale="linear")
