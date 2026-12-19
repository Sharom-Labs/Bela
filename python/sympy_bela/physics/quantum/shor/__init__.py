"""Shor's algorithm and helper functions: shells over the Rust core
(``bela_physics::quantum::gate::shor``)."""

import random

import sympy_bela._sympy_bela as _r
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.gate import Gate
from sympy_bela.physics.quantum.qexpr import QuantumError
from sympy_bela.physics.quantum.qft import QFT  # noqa: F401 - SymPy's import
from sympy_bela.physics.quantum.qubit import Qubit, measure_partial_oneshot  # noqa: F401

__all__ = []


class OrderFindingException(QuantumError):
    pass


class CMod(Gate):
    """A controlled mod gate."""

    @classmethod
    def _eval_args(cls, args):
        raise NotImplementedError("The CMod gate has not been completed.")

    @property
    def t(self):
        """Size of 1/2 input register.  First 1/2 holds output."""
        return self.label[0]

    @property
    def a(self):
        """Base of the controlled mod function."""
        return self.label[1]

    @property
    def N(self):
        """N is the type of modular arithmetic we are doing."""
        return self.label[2]


def shor(N):
    """Shor's factoring algorithm on the Integer N."""
    return _q_fn("shor", N, random.randrange(N - 2) + 2)


def period_find(a, N):
    """Finds the period of a in modulo N arithmetic."""
    return _q_fn("shor_period_find", a, N)


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

ratioize = _r._native_function("ratioize", _sys.modules[__name__])
getr = _r._native_function("getr", _sys.modules[__name__])

continued_fraction = _r._native_function(
    "continued_fraction_periodic", _sys.modules[__name__]
)
_continued_fraction_default = continued_fraction
