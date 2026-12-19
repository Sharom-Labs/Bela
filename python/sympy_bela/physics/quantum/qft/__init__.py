"""The quantum Fourier transform: class shells over the Rust core
(``bela_physics::quantum::gate::qft``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.physics.quantum.gate import Gate, OneQubitGate
from sympy_bela.physics.quantum.qexpr import _method

__all__ = ["IQFT", "QFT", "Rk", "RkGate"]


def _prop(name):
    return property(lambda self: _qn.q_method(self, name))


class RkGate(OneQubitGate):
    """This is the R_k gate of the QTF."""

    _q_role = "RkGate"
    gate_name = "Rk"
    gate_name_latex = "R"

    def __new__(cls, *args):
        return _qn.q_new(cls, args)

    k = _prop("k")
    targets = _prop("targets")

    @property
    def gate_name_plot(self):
        return rf"${self.gate_name_latex}_{self.k}$"


Rk = RkGate


class Fourier(Gate):
    """Superclass of Quantum Fourier and Inverse Quantum Fourier Gates."""

    _q_role = "Fourier"

    targets = property(lambda self: range(*(int(a) for a in self.label)))
    min_qubits = _prop("min_qubits")
    size = _prop("size")
    omega = _prop("omega")
    _represent_default_basis = _method("_represent_default_basis")
    _represent_ZGate = _method("_represent_ZGate")


class QFT(Fourier):
    """The forward quantum Fourier transform."""

    _q_role = "QFT"
    gate_name = "QFT"
    gate_name_latex = "QFT"

    _apply_operator_Qubit = _method("_apply_operator_Qubit")


class IQFT(Fourier):
    """The inverse quantum Fourier transform."""

    _q_role = "IQFT"
    gate_name = "IQFT"
    gate_name_latex = "{QFT^{-1}}"


_r._native_install(IQFT, "IQFT")

_r._native_install(QFT, "QFT")

_r._native_install(RkGate, "RkGate")
