"""Matplotlib based plotting of quantum circuits: the measurement mock-up
gates and the gate factories (plotting needs matplotlib)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Mul  # noqa: F401 - source global read by shared kernels
from sympy_bela.external import import_module
from sympy_bela.physics.quantum.gate import CGate, CGateS, Gate, OneQubitGate  # noqa: F401 - shared kernels

np = import_module("numpy")
matplotlib = import_module(
    "matplotlib", import_kwargs={"fromlist": ["pyplot"]}, catch=(RuntimeError,)
)
if np and matplotlib:
    pyplot = matplotlib.pyplot
    Line2D = matplotlib.lines.Line2D
    Circle = matplotlib.patches.Circle

__all__ = [
    "CircuitPlot",
    "CreateCGate",
    "CreateOneQubitGate",
    "Mx",
    "Mz",
    "circuit_plot",
    "labeller",
]


class CircuitPlot:
    """A class for managing a circuit plot."""

    scale = 1.0
    fontsize = 20.0
    linewidth = 1.0
    control_radius = 0.05
    not_radius = 0.15
    swap_delta = 0.05
    labels: list[str] = []  # noqa: RUF012 - SymPy's class attributes
    inits: dict[str, str] = {}  # noqa: RUF012
    label_buffer = 0.5


def circuit_plot(c, nqubits, **kwargs):
    """Draw the circuit diagram for the circuit with nqubits."""
    return CircuitPlot(c, nqubits, **kwargs)


def labeller(n, symbol="q"):
    """Autogenerate labels for wires of quantum circuits."""
    return [f"{symbol}_{n - i - 1}" for i in range(n)]


class Mz(OneQubitGate):
    """Mock-up of a z measurement gate."""

    measurement = True
    gate_name = "Mz"
    gate_name_latex = "M_z"


class Mx(OneQubitGate):
    """Mock-up of an x measurement gate."""

    measurement = True
    gate_name = "Mx"
    gate_name_latex = "M_x"


class CreateOneQubitGate(type):
    def __new__(mcl, name, latexname=None):
        if not latexname:
            latexname = name
        return type(
            name + "Gate",
            (OneQubitGate,),
            {"gate_name": name, "gate_name_latex": latexname},
        )


def CreateCGate(name, latexname=None):
    """Use a lexical closure to make a controlled gate."""
    if not latexname:
        latexname = name
    onequbitgate = CreateOneQubitGate(name, latexname)

    def ControlledGate(ctrls, target):
        return CGate(tuple(ctrls), onequbitgate(target))

    return ControlledGate


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(CircuitPlot, "CircuitPlot")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

render_label = _r._native_function("render_label", _sys.modules[__name__])
