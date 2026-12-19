"""Pauli operators and states: class shells over the Rust core
(``bela_physics::quantum::pauli``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.physics.quantum.operator import Operator
from sympy_bela.physics.quantum.qexpr import _method
from sympy_bela.physics.quantum.state import Bra, Ket

__all__ = [
    "SigmaMinus",
    "SigmaPlus",
    "SigmaX",
    "SigmaY",
    "SigmaZ",
    "SigmaZBra",
    "SigmaZKet",
    "qsimplify_pauli",
]


class SigmaOpBase(Operator):
    """Pauli sigma operator, base class"""

    _q_role = "SigmaOpBase"

    def __new__(cls, *args, **hints):
        return _qn.q_new(cls, args)

    @property
    def name(self):
        return self.args[0]

    @property
    def use_name(self):
        return bool(self.args[0]) is not False

    _eval_commutator_BosonOp = _method("_eval_commutator_BosonOp")
    _represent_default_basis = _method("_represent_default_basis")


class SigmaX(SigmaOpBase):
    """Pauli sigma x operator"""

    _q_role = "SigmaX"


class SigmaY(SigmaOpBase):
    """Pauli sigma y operator"""

    _q_role = "SigmaY"


class SigmaZ(SigmaOpBase):
    """Pauli sigma z operator"""

    _q_role = "SigmaZ"


class SigmaMinus(SigmaOpBase):
    """Pauli sigma minus operator"""

    _q_role = "SigmaMinus"


class SigmaPlus(SigmaOpBase):
    """Pauli sigma plus operator"""

    _q_role = "SigmaPlus"

    def _eval_mul(self, other):
        return self * other


class SigmaZKet(Ket):
    """Ket for a two-level system quantum system."""

    _q_role = "SigmaZKet"

    def __new__(cls, n):
        return _qn.q_new(cls, (n,))

    @property
    def n(self):
        return self.label[0]

    _eval_innerproduct_SigmaZBra = _method("_eval_innerproduct_SigmaZBra")
    _represent_default_basis = _method("_represent_default_basis")


class SigmaZBra(Bra):
    """Bra for a two-level quantum system."""

    _q_role = "SigmaZBra"

    def __new__(cls, n):
        return _qn.q_new(cls, (n,))

    @property
    def n(self):
        return self.label[0]


def _qsimplify_pauli_product(a, b):
    """Internal helper function for simplifying products of Pauli operators."""
    return _qn.q_call("qsimplify_pauli_product", a, b)


# Shared native descriptors for the retained method shapes.
_r._native_install(SigmaOpBase, "SigmaOpBase")

import sys as _sys

qsimplify_pauli = _r._native_function("qsimplify_pauli", _sys.modules[__name__])

# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(SigmaZBra, "SigmaZBra")
_r._native_install(SigmaZKet, "SigmaZKet")
