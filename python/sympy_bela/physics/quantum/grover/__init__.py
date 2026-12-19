"""Grover's algorithm and helper functions: class shells over the Rust
core (``bela_physics::quantum::gate::grover``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.basic as _b
from sympy_bela import _physics_native as _qn
from sympy_bela.core.basic import Atom, Basic
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.gate import Gate, _prop
from sympy_bela.physics.quantum.qexpr import _Registered
from sympy_bela.physics.quantum.qubit import IntQubit  # noqa: F401 - the basis states

__all__ = [
    "OracleGate",
    "WGate",
    "apply_grover",
    "grover_iteration",
    "superposition_basis",
]


class OracleGateFunction(_Registered, Atom):
    """Wrapper for python functions used in `OracleGate`s"""

    _q_role = "OracleGateFunction"

    def __new__(cls, function):
        if not callable(function):
            raise TypeError(f"Callable expected, got: {function!r}")
        # Equal to the wrappers of the same function (its content).
        obj = _b.basic_new_keyed(cls, (), (cls, function))
        obj.function = function
        return obj

    def _hashable_content(self):
        return type(self), self.function

    def __call__(self, *args):
        return self.function(*args)


class OracleGate(Gate):
    """A black box gate: flips the sign of the qubits an unknown function
    accepts."""

    _q_role = "OracleGate"
    gate_name = "V"
    gate_name_latex = "V"

    def __new__(cls, *args, **kwargs):
        # The callable (not a SymPy object) wrapped as SymPy does.
        args = tuple(
            OracleGateFunction(a) if callable(a) and not isinstance(a, Basic) else a
            for a in args
        )
        return _qn.q_new(cls, args)

    targets = _prop("targets")
    search_function = _prop("search_function")


class WGate(Gate):
    """General n qubit W Gate in Grover's algorithm."""

    _q_role = "WGate"
    gate_name = "W"
    gate_name_latex = "W"

    targets = _prop("targets")


def apply_grover(oracle, nqubits, iterations=None):
    """Applies grover's algorithm."""
    v = OracleGate(nqubits, oracle) if nqubits > 0 else None
    return _q_fn("apply_grover", v, nqubits, iterations)


import sys as _sys

superposition_basis = _r._native_function("superposition_basis", _sys.modules[__name__])
grover_iteration = _r._native_function("grover_iteration", _sys.modules[__name__])
