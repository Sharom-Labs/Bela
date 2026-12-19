"""Functions to parse a set of qasm commands into a SymPy Circuit: the line
helpers are in the Rust core (``gate::qasm``); ``Qasm`` dispatches each
command to its method."""

import sys as _sys
from math import prod  # noqa: F401 - live Source binding for native get_circuit

import sympy_bela._sympy_bela as _r
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.circuitplot import Mz  # noqa: F401 - native gate provider
from sympy_bela.physics.quantum.gate import CNOT, CPHASE, SWAP, CGate, CGateS, H, S, T, X, Z  # noqa: F401 - native gate providers

__all__ = ["Qasm"]


def read_qasm(lines):
    return Qasm(*lines.splitlines())


def read_qasm_file(filename):
    with open(filename) as f:
        return Qasm(*f.readlines())


def trim(line):
    """Remove everything following comment # characters in line."""
    return _q_fn("qasm_trim", line)


def nonblank(args):
    yield from _q_fn("qasm_nonblank", list(args))


def fullsplit(line):
    command, rest = _q_fn("qasm_fullsplit", line)
    return command, list(rest)


def fixcommand(c):
    """Fix Qasm command names."""
    return _q_fn("qasm_fixcommand", c)


def stripquotes(s):
    """Replace explicit quotes in a string."""
    return _q_fn("qasm_stripquotes", s)


class Qasm:
    """Class to form objects from Qasm lines"""

    def plot(self):
        from sympy_bela.physics.quantum.circuitplot import CircuitPlot

        circuit, labels = self.get_circuit(), self.get_labels()
        CircuitPlot(circuit, len(labels), labels=labels, inits=self.inits)


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(Qasm, "Qasm")


flip_index = _r._native_function("flip_index", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
get_index = _r._native_function("get_index", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
get_indices = _r._native_function("qasm.get_indices", _sys.modules[__name__])
