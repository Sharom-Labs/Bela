"""Bosonic quantum operators: class shells over the Rust core
(``bela_physics::quantum::boson``)."""

from sympy_bela import _physics_native as _qn
from sympy_bela.physics.quantum.operator import Operator
from sympy_bela.physics.quantum.qexpr import _method, _r
from sympy_bela.physics.quantum.state import Bra, Ket

__all__ = [
    "BosonCoherentBra",
    "BosonCoherentKet",
    "BosonFockBra",
    "BosonFockKet",
    "BosonOp",
]


class BosonOp(Operator):
    """A bosonic operator that satisfies [a, Dagger(a)] == 1."""

    _q_role = "BosonOp"

    def __new__(cls, *args, **hints):
        return _qn.q_new(cls, args)

    @property
    def name(self):
        return self.args[0]

    @property
    def is_annihilation(self):
        return bool(self.args[1])

    _eval_commutator_BosonOp = _method("_eval_commutator_BosonOp")
    _eval_commutator_FermionOp = _method("_eval_commutator_FermionOp")
    _eval_anticommutator_BosonOp = _method("_eval_anticommutator_BosonOp")


class BosonFockKet(Ket):
    """Fock state ket for a bosonic mode."""

    _q_role = "BosonFockKet"

    def __new__(cls, n):
        return _qn.q_new(cls, (n,))

    @property
    def n(self):
        return self.label[0]

    _eval_innerproduct_BosonFockBra = _method("_eval_innerproduct_BosonFockBra")
    _apply_from_right_to_BosonOp = _method("_apply_from_right_to_BosonOp")


class BosonFockBra(Bra):
    """Fock state bra for a bosonic mode."""

    _q_role = "BosonFockBra"

    def __new__(cls, n):
        return _qn.q_new(cls, (n,))

    @property
    def n(self):
        return self.label[0]


class BosonCoherentKet(Ket):
    """Coherent state ket for a bosonic mode."""

    _q_role = "BosonCoherentKet"

    def __new__(cls, alpha):
        return _qn.q_new(cls, (alpha,))

    @property
    def alpha(self):
        return self.label[0]

    _eval_innerproduct_BosonCoherentBra = _method("_eval_innerproduct_BosonCoherentBra")
    _apply_from_right_to_BosonOp = _method("_apply_from_right_to_BosonOp")


class BosonCoherentBra(Bra):
    """Coherent state bra for a bosonic mode."""

    _q_role = "BosonCoherentBra"

    def __new__(cls, alpha):
        return _qn.q_new(cls, (alpha,))

    @property
    def alpha(self):
        return self.label[0]

    _apply_operator_BosonOp = _method("_apply_operator_BosonOp")


# Shared native descriptors for the retained method shapes.
_r._native_install(BosonOp, "BosonOp")

# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(BosonCoherentBra, "BosonCoherentBra")
_r._native_install(BosonCoherentKet, "BosonCoherentKet")
_r._native_install(BosonFockBra, "BosonFockBra")
_r._native_install(BosonFockKet, "BosonFockKet")
