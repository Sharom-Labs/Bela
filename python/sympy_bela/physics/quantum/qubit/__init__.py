"""Qubits for quantum computing: class shells over the Rust core
(``bela_physics::quantum::qubit``)."""

import random

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.qexpr import QuantumError, _method  # noqa: F401
from sympy_bela.physics.quantum.represent import represent
from sympy_bela.physics.quantum.state import Bra, Ket, State

__all__ = [
    "IntQubit",
    "IntQubitBra",
    "Qubit",
    "QubitBra",
    "matrix_to_density",
    "matrix_to_qubit",
    "measure_all",
    "measure_all_oneshot",
    "measure_partial",
    "measure_partial_oneshot",
    "qubit_to_matrix",
]


class QubitState(State):
    """Base class for Qubit and QubitBra."""

    _q_role = "QubitState"

    def __new__(cls, *args, **kwargs):
        return _qn.q_new(cls, args, **kwargs)

    @property
    def dimension(self):
        """The number of Qubits in the state."""
        return _qn.q_method(self, "dimension")

    @property
    def nqubits(self):
        return _qn.q_method(self, "nqubits")

    @property
    def qubit_values(self):
        """Returns the values of the qubits as a tuple."""
        return self.label

    def __len__(self):
        return _qn.q_method(self, "__len__")

    def __getitem__(self, bit):
        return _qn.q_method(self, "__getitem__", bit)

    flip = _method("flip")


class Qubit(QubitState, Ket):
    """A multi-qubit ket in the computational (z) basis."""

    _q_role = "Qubit"

    _eval_innerproduct_QubitBra = _method("_eval_innerproduct_QubitBra")
    _represent_default_basis = _method("_represent_default_basis")
    _represent_ZGate = _method("_represent_ZGate")
    _eval_trace = _method("_eval_trace")


class QubitBra(QubitState, Bra):
    """A multi-qubit bra in the computational (z) basis."""

    _q_role = "QubitBra"


class IntQubitState(QubitState):
    """A base class for qubits that work with binary representations."""

    _q_role = "IntQubitState"

    as_int = _method("as_int")


class IntQubit(IntQubitState, Qubit):
    """A qubit ket that store integers as binary numbers in qubit values."""

    _q_role = "IntQubit"

    _eval_innerproduct_IntQubitBra = _method("_eval_innerproduct_IntQubitBra")


class IntQubitBra(IntQubitState, QubitBra):
    """A qubit bra that store integers as binary numbers in qubit values."""

    _q_role = "IntQubitBra"


def matrix_to_qubit(matrix):
    """Convert from the matrix repr. to a sum of Qubit objects."""
    return _qn.q_call("matrix_to_qubit", matrix)


def qubit_to_matrix(qubit, format="sympy"):
    """Converts an Add/Mul of Qubit objects into it's matrix representation"""
    return represent(qubit, format=format)


def measure_all(qubit, format="sympy", normalize=True):
    """Perform an ensemble measurement of all qubits."""
    return list(_q_fn("measure_all", qubit, format, normalize))


def measure_partial(qubit, bits, format="sympy", normalize=True):
    """Perform a partial ensemble measure on the specified qubits."""
    return list(_q_fn("measure_partial", qubit, bits, format, normalize))


def measure_partial_oneshot(qubit, bits, format="sympy"):
    """Perform a partial oneshot measurement on the specified qubits."""
    return _q_fn("measure_partial_oneshot", qubit, bits, format, random.random())


def measure_all_oneshot(qubit, format="sympy"):
    """Perform a oneshot ensemble measurement on all qubits."""
    return _q_fn("measure_all_oneshot", qubit, format, random.random())


# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(IntQubit, "IntQubit")
_r._native_install(IntQubitBra, "IntQubitBra")
_r._native_install(Qubit, "Qubit")
_r._native_install(QubitBra, "QubitBra")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

matrix_to_density = _r._native_function("matrix_to_density", _sys.modules[__name__])
