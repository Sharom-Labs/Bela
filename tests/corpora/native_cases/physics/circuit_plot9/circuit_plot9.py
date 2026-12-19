"""Generic plot-state operations; rendering requires an external runtime."""

from _native_case_types import ST, E, T

KEY = T("sympy.physics.quantum.circuitplot.CircuitPlot")


def plot():
    return ST("_obj_new", KEY)


CASES = [
    ("CircuitPlot.update", [plot(), {T("scale"): 2}], {}),
    ("CircuitPlot.update", [plot(), [(T("labels"), [T("q0")])]], {}),
    ("CircuitPlot.update", [plot(), None], {}),
    ("CircuitPlot.control_line", [plot(), 0, 0, 1], {}),
    ("CircuitPlot.control_point", [plot(), 0, 0], {}),
    ("CircuitPlot.not_point", [plot(), 0, 0], {}),
    ("CircuitPlot.one_qubit_box", [plot(), "U", 0, 0], {}),
    ("CircuitPlot.swap_point", [plot(), 0, 0], {}),
    ("CircuitPlot.two_qubit_box", [plot(), "U", 0, 0], {}),
    ("render_label", [T("q0")], {}),
    ("render_label", [T("q0"), {T("q0"): T("0")}], {}),
    # Explicit state must not populate the function's empty default.
    ("render_label", [T("q0")], {}),
    ("render_label", [T("q0"), {T("q0"): 0}], {}),
    ("render_label", [E("Symbol('q0')"), {E("Symbol('q0')"): 0}], {}),
    ("render_label", [1, {1: 0}], {}),
]
