"""Fermionic quantum operators: class shells over the Rust core."""

from sympy_bela import _physics_native as _qn
from sympy_bela.physics.quantum.operator import Operator
from sympy_bela.physics.quantum.qexpr import _r
from sympy_bela.physics.quantum.state import Bra, Ket

__all__ = ["FermionFockBra", "FermionFockKet", "FermionOp"]


class FermionOp(Operator):
    """A fermionic operator that satisfies {c, Dagger(c)} == 1."""

    _q_role = "FermionOp"

    def __new__(cls, *args, **hints):
        return _qn.q_new(cls, args)

    @property
    def name(self):
        return self.args[0]

    @property
    def is_annihilation(self):
        return bool(self.args[1])


class FermionFockKet(Ket):
    """Fock state ket for a fermionic mode."""

    _q_role = "FermionFockKet"

    def __new__(cls, n):
        return _qn.q_new(cls, (n,))

    @property
    def n(self):
        return self.label[0]


class FermionFockBra(Bra):
    """Fock state bra for a fermionic mode."""

    _q_role = "FermionFockBra"

    def __new__(cls, n):
        return _qn.q_new(cls, (n,))

    @property
    def n(self):
        return self.label[0]


# Shared native descriptors for the retained method shapes.
_r._native_install(FermionOp, "FermionOp")

# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(FermionFockBra, "FermionFockBra")
_r._native_install(FermionFockKet, "FermionFockKet")
