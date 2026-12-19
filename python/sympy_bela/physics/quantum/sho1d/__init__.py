"""Simple Harmonic Oscillator 1-Dimension: class shells over the Rust core
(``bela_physics::quantum::sho1d``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core.symbol import Symbol
from sympy_bela.physics.quantum.operator import Operator
from sympy_bela.physics.quantum.qexpr import _method
from sympy_bela.physics.quantum.state import Bra, Ket, State

__all__ = [
    "Hamiltonian",
    "LoweringOp",
    "NumberOp",
    "RaisingOp",
    "SHOBra",
    "SHOKet",
    "SHOOp",
    "SHOState",
]


class SHOOp(Operator):
    """A base class for the SHO Operators (of one argument)."""

    _q_role = "SHOOp"

    _apply_operator_SHOKet = _method("_apply_operator_SHOKet")
    _represent_default_basis = _method("_represent_default_basis")
    _represent_XOp = _method("_represent_XOp")
    _represent_NumberOp = _method("_represent_NumberOp")


class RaisingOp(SHOOp):
    """The Raising Operator or a^dagger."""

    _q_role = "RaisingOp"

    _eval_rewrite_as_xp = _method("_eval_rewrite_as_xp")
    _eval_commutator_LoweringOp = _method("_eval_commutator_LoweringOp")
    _eval_commutator_NumberOp = _method("_eval_commutator_NumberOp")


class LoweringOp(SHOOp):
    """The Lowering Operator or 'a'."""

    _q_role = "LoweringOp"

    _eval_rewrite_as_xp = _method("_eval_rewrite_as_xp")
    _eval_commutator_RaisingOp = _method("_eval_commutator_RaisingOp")
    _eval_commutator_NumberOp = _method("_eval_commutator_NumberOp")


class NumberOp(SHOOp):
    """The Number Operator is simply a^dagger*a."""

    _q_role = "NumberOp"

    _eval_rewrite_as_a = _method("_eval_rewrite_as_a")
    _eval_rewrite_as_xp = _method("_eval_rewrite_as_xp")
    _eval_rewrite_as_H = _method("_eval_rewrite_as_H")
    _eval_commutator_Hamiltonian = _method("_eval_commutator_Hamiltonian")
    _eval_commutator_RaisingOp = _method("_eval_commutator_RaisingOp")
    _eval_commutator_LoweringOp = _method("_eval_commutator_LoweringOp")


class Hamiltonian(SHOOp):
    """The Hamiltonian Operator."""

    _q_role = "Hamiltonian"

    _eval_rewrite_as_a = _method("_eval_rewrite_as_a")
    _eval_rewrite_as_xp = _method("_eval_rewrite_as_xp")
    _eval_rewrite_as_N = _method("_eval_rewrite_as_N")
    _eval_commutator_NumberOp = _method("_eval_commutator_NumberOp")


class SHOState(State):
    """State class for SHO states"""

    _q_role = "SHOState"

    @property
    def n(self):
        return self.args[0]


class SHOKet(SHOState, Ket):
    """1D eigenket."""

    _q_role = "SHOKet"

    _eval_innerproduct_SHOBra = _method("_eval_innerproduct_SHOBra")
    _represent_default_basis = _method("_represent_default_basis")
    _represent_NumberOp = _method("_represent_NumberOp")


class SHOBra(SHOState, Bra):
    """A time-independent Bra in SHO."""

    _q_role = "SHOBra"

    _represent_default_basis = _method("_represent_default_basis")
    _represent_NumberOp = _method("_represent_NumberOp")


ad = RaisingOp("a")
a = LoweringOp("a")
H = Hamiltonian("H")
N = NumberOp("N")
omega = Symbol("omega")
m = Symbol("m")

# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(SHOBra, "SHOBra")
_r._native_install(SHOKet, "SHOKet")
