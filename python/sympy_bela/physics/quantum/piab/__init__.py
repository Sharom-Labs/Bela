"""1D quantum particle in a box: class shells over the Rust core
(``bela_physics::quantum::piab``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core.symbol import Symbol
from sympy_bela.physics.quantum.operator import HermitianOperator
from sympy_bela.physics.quantum.qexpr import _method
from sympy_bela.physics.quantum.state import Bra, Ket

m = Symbol("m")
L = Symbol("L")

__all__ = ["PIABBra", "PIABHamiltonian", "PIABKet"]


class PIABHamiltonian(HermitianOperator):
    """Particle in a box Hamiltonian operator."""

    _q_role = "PIABHamiltonian"

    _apply_operator_PIABKet = _method("_apply_operator_PIABKet")


class PIABKet(Ket):
    """Particle in a box eigenket."""

    _q_role = "PIABKet"

    _represent_default_basis = _method("_represent_default_basis")
    _represent_XOp = _method("_represent_XOp")
    _eval_innerproduct_PIABBra = _method("_eval_innerproduct_PIABBra")


class PIABBra(Bra):
    """Particle in a box eigenbra."""

    _q_role = "PIABBra"


# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(PIABBra, "PIABBra")
_r._native_install(PIABKet, "PIABKet")
