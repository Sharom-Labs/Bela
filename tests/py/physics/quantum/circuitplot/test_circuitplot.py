"""CircuitPlot drawing, backend errors and render_label, against SymPy with a
recording matplotlib stand-in."""

from types import SimpleNamespace

import pytest
import sympy.physics.quantum.circuitplot as reference
import sympy.physics.quantum.gate as reference_gates
import sympy_bela.sympy.physics.quantum.circuitplot as ours
import sympy_bela.sympy.physics.quantum.gate as our_gates


def outcome(call):
    try:
        return "ok", call()
    except Exception as error:  # noqa: BLE001 - live-reference exception parity
        return type(error).__name__, str(error)


def bare(module):
    return object.__new__(module.CircuitPlot)


@pytest.mark.parametrize("missing", ["np", "matplotlib"])
def test_optional_backend_failure_order(monkeypatch, missing):
    def run(module):
        monkeypatch.setattr(module, "np", object())
        monkeypatch.setattr(module, "matplotlib", object())
        monkeypatch.setattr(module, missing, None)
        p = bare(module)
        return outcome(lambda: module.CircuitPlot.__init__(p, object(), object()))

    assert run(ours) == run(reference)


def backend(module, monkeypatch):
    trace = []

    class Axes:
        def __getattr__(self, name):
            def call(*args, **kwargs):
                trace.append((name, args, kwargs))

            return call

    axes = Axes()

    class Figure:
        def add_subplot(self, *args, **kwargs):
            trace.append(("add_subplot", args, kwargs))
            return axes

        def findobj(self):
            return [axes]

    def figure(*args, **kwargs):
        trace.append(("figure", args, kwargs))
        return Figure()

    def arange(start, stop, step, **kwargs):
        trace.append(("arange", (start, stop, step), kwargs))
        return [i * step for i in range(int(stop / step))]

    def line(*args, **kwargs):
        return "line", args, kwargs

    def circle(*args, **kwargs):
        return "circle", args, kwargs

    monkeypatch.setattr(module, "np", SimpleNamespace(arange=arange))
    monkeypatch.setattr(module, "matplotlib", object())
    monkeypatch.setattr(module, "pyplot", SimpleNamespace(figure=figure), raising=False)
    monkeypatch.setattr(module, "Line2D", line, raising=False)
    monkeypatch.setattr(module, "Circle", circle, raising=False)
    return trace


@pytest.mark.parametrize(
    "method,args",
    [
        ("one_qubit_box", ("U", 0, 1)),
        ("control_line", (0, 0, 1)),
        ("control_point", (0, 1)),
        ("not_point", (0, 1)),
        ("swap_point", (0, 1)),
    ],
)
def test_drawing_uses_live_factories(monkeypatch, method, args):
    def run(module):
        trace = backend(module, monkeypatch)
        p = bare(module)
        p._gate_grid = [0.0, 1.0]
        p._wire_grid = [0.0, 1.0]
        p._axes = SimpleNamespace(
            text=lambda *args, **kwargs: trace.append(("text", args, kwargs)),
            add_line=lambda value: trace.append(("add_line", value)),
            add_patch=lambda value: trace.append(("add_patch", value)),
        )
        getattr(p, method)(*args)
        return trace

    assert run(ours) == run(reference)


def test_complete_plot_callback_trace(monkeypatch):
    def run(module, gates):
        trace = backend(module, monkeypatch)
        module.CircuitPlot(
            gates.CNOT(1, 0) * module.Mz(1) * gates.H(0),
            2,
            labels=["q0", "q1"],
            inits={"q0": "0"},
        )
        return trace

    assert run(ours, our_gates) == run(reference, reference_gates)


@pytest.mark.parametrize("value", [None, 1, [], [("scale", 2)], {"scale": 3}])
def test_update_errors_and_state(value):
    def run(module):
        p = bare(module)
        return outcome(lambda: p.update(value))

    assert run(ours) == run(reference)


@pytest.mark.parametrize(
    "label,inits",
    [
        ("q0", {"q0": None}),
        ("q0", {"q0": ""}),
        (1, {1: 0}),
        ((), {}),
        (("q0",), {}),
        (("q0", "q1"), {}),
        (("q0", "q1"), {("q0", "q1"): "0"}),
    ],
)
def test_render_label(label, inits):
    assert outcome(lambda: ours.render_label(label, inits)) == outcome(
        lambda: reference.render_label(label, inits)
    )


def test_grid_failure_does_not_publish_partial_state(monkeypatch):
    def run(module):
        calls = []

        def arange(*args, **kwargs):
            calls.append((args, kwargs))
            if len(calls) == 2:
                raise ValueError("gate grid failed")
            return [0.0]

        monkeypatch.setattr(module, "np", SimpleNamespace(arange=arange))
        p = bare(module)
        p.nqubits = p.ngates = 1
        result = outcome(p._create_grid)
        return result, calls, p.__dict__

    assert run(ours) == run(reference)
