"""Gates that act on qubits: class shells over the Rust core
(``bela_physics::quantum::gate``)."""

import random

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.mul import Mul
from sympy_bela.core.numbers import Integer
from sympy_bela.core.singleton import S as _S
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.matrixcache import matrix_cache  # noqa: F401 - live native binding
from sympy_bela.physics.quantum.operator import HermitianOperator, UnitaryOperator
from sympy_bela.physics.quantum.qexpr import _method

__all__ = [  # noqa: RUF022 - SymPy's order
    "Gate",
    "CGate",
    "UGate",
    "OneQubitGate",
    "TwoQubitGate",
    "IdentityGate",
    "HadamardGate",
    "XGate",
    "YGate",
    "ZGate",
    "TGate",
    "PhaseGate",
    "SwapGate",
    "CNotGate",
    # Aliased gate names
    "CNOT",
    "SWAP",
    "H",
    "X",
    "Y",
    "Z",
    "T",
    "S",
    "Phase",
    "normalized",
    "gate_sort",
    "gate_simp",
    "random_circuit",
    "CPHASE",
    "CGateS",
]


_normalized = True


def _prop(name):
    return property(lambda self: _qn.q_method(self, name))


class Gate(UnitaryOperator):
    """Non-controlled unitary gate operator that acts on qubits."""

    _q_role = "Gate"
    _label_separator = ","
    gate_name = "G"
    gate_name_latex = "G"

    nqubits = _prop("nqubits")
    min_qubits = _prop("min_qubits")
    targets = _prop("targets")

    @property
    def gate_name_plot(self):
        return rf"${self.gate_name_latex}$"

    get_target_matrix = _method("get_target_matrix")
    _apply_operator_IntQubit = _method("_apply_operator_IntQubit")
    _apply_operator_Qubit = _method("_apply_operator_Qubit")
    _represent_default_basis = _method("_represent_default_basis")
    _represent_ZGate = _method("_represent_ZGate")

    def plot_gate(self, axes, gate_idx, gate_grid, wire_grid):
        raise NotImplementedError("plot_gate is not implemented.")


class CGate(Gate):
    """A general unitary gate with control qubits."""

    _q_role = "CGate"
    gate_name = "C"
    gate_name_latex = "C"
    control_value = _S.One
    simplify_cgate = False

    nqubits = _prop("nqubits")
    min_qubits = _prop("min_qubits")
    targets = _prop("targets")
    controls = _prop("controls")
    gate = _prop("gate")

    def plot_gate(self, circ_plot, gate_idx):
        """Plot the controlled gate."""
        wires = [int(w) for w in (*self.controls, *self.targets)]
        circ_plot.control_line(gate_idx, min(wires), max(wires))
        for c in self.controls:
            circ_plot.control_point(gate_idx, int(c))
        if self.simplify_cgate:
            if self.gate.gate_name == "X":
                self.gate.plot_gate_plus(circ_plot, gate_idx)
            elif self.gate.gate_name == "Z":
                circ_plot.control_point(gate_idx, self.targets[0])
            else:
                self.gate.plot_gate(circ_plot, gate_idx)
        else:
            self.gate.plot_gate(circ_plot, gate_idx)


class CGateS(CGate):
    """Version of CGate that allows gate simplifications."""

    _q_role = "CGateS"
    simplify_cgate = True


class UGate(Gate):
    """General gate specified by a set of targets and a target matrix."""

    _q_role = "UGate"
    gate_name = "U"
    gate_name_latex = "U"

    targets = _prop("targets")

    def plot_gate(self, circ_plot, gate_idx):
        circ_plot.one_qubit_box(self.gate_name_plot, gate_idx, int(self.targets[0]))


class OneQubitGate(Gate):
    """A single qubit unitary gate base class."""

    _q_role = "OneQubitGate"
    nqubits = _S.One

    def plot_gate(self, circ_plot, gate_idx):
        circ_plot.one_qubit_box(self.gate_name_plot, gate_idx, int(self.targets[0]))

    _eval_commutator = _method("_eval_commutator")
    _eval_anticommutator = _method("_eval_anticommutator")


class TwoQubitGate(Gate):
    """A two qubit unitary gate base class."""

    _q_role = "TwoQubitGate"
    nqubits = Integer(2)


class IdentityGate(OneQubitGate):
    """The single qubit identity gate."""

    _q_role = "IdentityGate"
    is_hermitian = True
    gate_name = "1"
    gate_name_latex = "1"


class HadamardGate(HermitianOperator, OneQubitGate):
    """The single qubit Hadamard gate."""

    _q_role = "HadamardGate"
    gate_name = "H"
    gate_name_latex = "H"

    _eval_commutator_XGate = _method("_eval_commutator_XGate")
    _eval_commutator_YGate = _method("_eval_commutator_YGate")
    _eval_commutator_ZGate = _method("_eval_commutator_ZGate")
    _eval_anticommutator_XGate = _method("_eval_anticommutator_XGate")
    _eval_anticommutator_YGate = _method("_eval_anticommutator_YGate")
    _eval_anticommutator_ZGate = _method("_eval_anticommutator_ZGate")


class XGate(HermitianOperator, OneQubitGate):
    """The single qubit X, or NOT, gate."""

    _q_role = "XGate"
    gate_name = "X"
    gate_name_latex = "X"

    def plot_gate_plus(self, circ_plot, gate_idx):
        circ_plot.not_point(gate_idx, int(self.label[0]))

    _eval_commutator_YGate = _method("_eval_commutator_YGate")
    _eval_anticommutator_XGate = _method("_eval_anticommutator_XGate")
    _eval_anticommutator_YGate = _method("_eval_anticommutator_YGate")
    _eval_anticommutator_ZGate = _method("_eval_anticommutator_ZGate")


class YGate(HermitianOperator, OneQubitGate):
    """The single qubit Y gate."""

    _q_role = "YGate"
    gate_name = "Y"
    gate_name_latex = "Y"

    _eval_commutator_ZGate = _method("_eval_commutator_ZGate")
    _eval_anticommutator_YGate = _method("_eval_anticommutator_YGate")
    _eval_anticommutator_ZGate = _method("_eval_anticommutator_ZGate")


class ZGate(HermitianOperator, OneQubitGate):
    """The single qubit Z gate."""

    _q_role = "ZGate"
    gate_name = "Z"
    gate_name_latex = "Z"

    _eval_commutator_XGate = _method("_eval_commutator_XGate")
    _eval_anticommutator_YGate = _method("_eval_anticommutator_YGate")


class PhaseGate(OneQubitGate):
    """The single qubit phase, or S, gate."""

    _q_role = "PhaseGate"
    is_hermitian = False
    gate_name = "S"
    gate_name_latex = "S"

    _eval_commutator_ZGate = _method("_eval_commutator_ZGate")
    _eval_commutator_TGate = _method("_eval_commutator_TGate")


class TGate(OneQubitGate):
    """The single qubit pi/8 gate."""

    _q_role = "TGate"
    is_hermitian = False
    gate_name = "T"
    gate_name_latex = "T"

    _eval_commutator_ZGate = _method("_eval_commutator_ZGate")
    _eval_commutator_PhaseGate = _method("_eval_commutator_PhaseGate")


H = HadamardGate
X = XGate
Y = YGate
Z = ZGate
T = TGate
Phase = S = PhaseGate


class CNotGate(HermitianOperator, CGate, TwoQubitGate):
    """Two qubit controlled-NOT."""

    _q_role = "CNotGate"
    gate_name = "CNOT"
    gate_name_latex = r"\text{CNOT}"
    simplify_cgate = True

    min_qubits = _prop("min_qubits")
    targets = _prop("targets")
    controls = _prop("controls")
    gate = _prop("gate")

    _eval_commutator_ZGate = _method("_eval_commutator_ZGate")
    _eval_commutator_TGate = _method("_eval_commutator_TGate")
    _eval_commutator_PhaseGate = _method("_eval_commutator_PhaseGate")
    _eval_commutator_XGate = _method("_eval_commutator_XGate")
    _eval_commutator_CNotGate = _method("_eval_commutator_CNotGate")


class SwapGate(TwoQubitGate):
    """Two qubit SWAP gate."""

    _q_role = "SwapGate"
    is_hermitian = True
    gate_name = "SWAP"
    gate_name_latex = r"\text{SWAP}"

    _represent_ZGate = _method("_represent_ZGate")

    def plot_gate(self, circ_plot, gate_idx):
        wires = [int(t) for t in self.targets]
        circ_plot.control_line(gate_idx, min(wires), max(wires))
        circ_plot.swap_point(gate_idx, min(wires))
        circ_plot.swap_point(gate_idx, max(wires))


CNOT = CNotGate
SWAP = SwapGate


def represent_zbasis(controls, targets, target_matrix, nqubits, format="sympy"):
    """Represent a gate with controls, targets and target_matrix."""
    return _q_fn(
        "represent_zbasis",
        tuple(controls),
        tuple(targets),
        target_matrix,
        nqubits,
        format,
    )


def random_circuit(ngates, nqubits, gate_space=(X, Y, Z, S, T, H, CNOT, SWAP)):
    """Return a random circuit of ngates and nqubits."""
    qubit_space = range(nqubits)
    result = []
    for _ in range(ngates):
        g = random.choice(gate_space)
        if g in (CNotGate, SwapGate):
            g = g(*random.sample(qubit_space, 2))
        else:
            g = g(random.choice(qubit_space))
        result.append(g)
    return Mul(*result)


def zx_basis_transform(self, format="sympy"):
    """Transformation matrix from Z to X basis."""
    return _q_fn("get_matrix", "ZX", format)


def zy_basis_transform(self, format="sympy"):
    """Transformation matrix from Z to Y basis."""
    return _q_fn("get_matrix", "ZY", format)


# UGate stores an immutable matrix, unlike the cached mutable gate matrices.
_r._native_install(UGate, "UGate")

_r._native_install(CGate, "CGate")

_r._native_install(SwapGate, "SwapGate")

import sys as _sys

gate_sort = _r._native_function("gate_sort", _sys.modules[__name__])
gate_simp = _r._native_function("gate_simp", _sys.modules[__name__])
CPHASE = _r._native_function("CPHASE", _sys.modules[__name__])


for _matrix_gate in (IdentityGate, XGate, YGate, ZGate, PhaseGate, TGate):
    _r._native_install(_matrix_gate, _matrix_gate.__name__)
del _matrix_gate


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(HadamardGate, "HadamardGate")


# Shared-table operations (scaffolded by just/native/new_op.py).
normalized = _r._native_function("normalized", _sys.modules[__name__])
normalized(True)
