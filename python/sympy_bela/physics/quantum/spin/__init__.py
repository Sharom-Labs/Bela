"""Quantum mechanical angular momentum: class shells over the Rust core
(``bela_physics::quantum::spin``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.expr import Expr
from sympy_bela.physics.quantum.cg import CG  # noqa: F401 - couple and uncouple build CG
from sympy_bela.physics.quantum.constants import hbar  # noqa: F401 - live shared-kernel constant
from sympy_bela.physics.quantum.operator import HermitianOperator, Operator, UnitaryOperator
from sympy_bela.physics.quantum.qexpr import _method, _Registered
from sympy_bela.physics.quantum.state import Bra, Ket, State
from sympy_bela.sympy import KroneckerDelta  # noqa: F401 - live native matrix-element global

__all__ = [  # noqa: RUF022 - SymPy's order
    "Jplus",
    "Jminus",
    "Jx",
    "Jy",
    "Jz",
    "J2",
    "Rotation",
    "WignerD",
    "JxKet",
    "JxBra",
    "JyKet",
    "JyBra",
    "JzKet",
    "JzBra",
    "JzOp",
    "J2Op",
    "JxKetCoupled",
    "JxBraCoupled",
    "JyKetCoupled",
    "JyBraCoupled",
    "JzKetCoupled",
    "JzBraCoupled",
    "couple",
    "uncouple",
]


class SpinOpBase:
    """Base class for spin operators."""

    _q_role = "SpinOpBase"

    @property
    def name(self):
        return self.args[0]

    matrix_element = _method("matrix_element")
    _represent_default_basis = _method("_represent_default_basis")
    _represent_JzOp = _method("_represent_JzOp")


class JplusOp(SpinOpBase, Operator):
    """The J+ operator."""

    _q_role = "JplusOp"
    _coord = "+"
    basis = "Jz"
    _eval_rewrite_as_xyz = _method("_eval_rewrite_as_xyz")


class JminusOp(SpinOpBase, Operator):
    """The J- operator."""

    _q_role = "JminusOp"
    _coord = "-"
    basis = "Jz"
    _eval_rewrite_as_xyz = _method("_eval_rewrite_as_xyz")


class JxOp(SpinOpBase, HermitianOperator):
    """The Jx operator."""

    _q_role = "JxOp"
    _coord = "x"
    basis = "Jx"
    _eval_rewrite_as_plusminus = _method("_eval_rewrite_as_plusminus")


class JyOp(SpinOpBase, HermitianOperator):
    """The Jy operator."""

    _q_role = "JyOp"
    _coord = "y"
    basis = "Jy"
    _eval_rewrite_as_plusminus = _method("_eval_rewrite_as_plusminus")


class JzOp(SpinOpBase, HermitianOperator):
    """The Jz operator."""

    _q_role = "JzOp"
    _coord = "z"
    basis = "Jz"


class J2Op(SpinOpBase, HermitianOperator):
    """The J^2 operator."""

    _q_role = "J2Op"
    _coord = "2"
    _eval_rewrite_as_xyz = _method("_eval_rewrite_as_xyz")
    _eval_rewrite_as_plusminus = _method("_eval_rewrite_as_plusminus")


class Rotation(UnitaryOperator):
    """Wigner D operator in terms of Euler angles."""

    _q_role = "Rotation"

    @property
    def alpha(self):
        return self.label[0]

    @property
    def beta(self):
        return self.label[1]

    @property
    def gamma(self):
        return self.label[2]


class WignerD(_Registered, Expr):
    """Wigner-D function."""

    _q_role = "WignerD"
    is_commutative = True

    def __new__(cls, *args, **hints):
        obj = _qn.q_new(cls, args)
        if hints.get("evaluate", False):
            return _qn.q_call("wigner_d_eval", obj)
        return obj

    j, m, mp, alpha, beta, gamma = (
        property(lambda self, i=i: self.args[i]) for i in range(6)
    )


Jx = JxOp("J")
Jy = JyOp("J")
Jz = JzOp("J")
J2 = J2Op("J")
Jplus = JplusOp("J")
Jminus = JminusOp("J")


class SpinState(State):
    """Base class for angular momentum states."""

    _q_role = "SpinState"
    _label_separator = ","

    def __new__(cls, j, m):
        return _qn.q_new(cls, (j, m))

    @property
    def j(self):
        return self.label[0]

    @property
    def m(self):
        return self.label[1]

    _eval_rewrite_as_Jx = _method("_eval_rewrite_as_Jx")
    _eval_rewrite_as_Jy = _method("_eval_rewrite_as_Jy")
    _eval_rewrite_as_Jz = _method("_eval_rewrite_as_Jz")


class JxKet(SpinState, Ket):
    """Eigenket of Jx."""

    _q_role = "JxKet"


class JxBra(SpinState, Bra):
    """Eigenbra of Jx."""

    _q_role = "JxBra"


class JyKet(SpinState, Ket):
    """Eigenket of Jy."""

    _q_role = "JyKet"


class JyBra(SpinState, Bra):
    """Eigenbra of Jy."""

    _q_role = "JyBra"


class JzKet(SpinState, Ket):
    """Eigenket of Jz."""

    _q_role = "JzKet"


class JzBra(SpinState, Bra):
    """Eigenbra of Jz."""

    _q_role = "JzBra"


class CoupledSpinState(SpinState):
    """Base class for coupled angular momentum states."""

    _q_role = "CoupledSpinState"

    def __new__(cls, j, m, jn, *jcoupling):
        return _qn.q_new(cls, (j, m, jn, *jcoupling))

    @property
    def jn(self):
        return self.label[2]

    @property
    def coupling(self):
        return self.label[3]

    @property
    def coupled_jn(self):
        return _qn.q_attr(self, "coupled_jn")

    @property
    def coupled_n(self):
        return _qn.q_attr(self, "coupled_n")

    _represent_coupled_base = _method("_represent_coupled_base")


class JxKetCoupled(CoupledSpinState, Ket):
    """Coupled eigenket of Jx."""

    _q_role = "JxKetCoupled"


class JxBraCoupled(CoupledSpinState, Bra):
    """Coupled eigenbra of Jx."""

    _q_role = "JxBraCoupled"


class JyKetCoupled(CoupledSpinState, Ket):
    """Coupled eigenket of Jy."""

    _q_role = "JyKetCoupled"


class JyBraCoupled(CoupledSpinState, Bra):
    """Coupled eigenbra of Jy."""

    _q_role = "JyBraCoupled"


class JzKetCoupled(CoupledSpinState, Ket):
    """Coupled eigenket of Jz."""

    _q_role = "JzKetCoupled"


class JzBraCoupled(CoupledSpinState, Bra):
    """Coupled eigenbra of Jz."""

    _q_role = "JzBraCoupled"


m_values = _r._native_function("m_values", sys.modules[__name__])


couple = _r._native_function("couple", sys.modules[__name__])


uncouple = _r._native_function("uncouple", sys.modules[__name__])

_r._native_install(J2Op, "J2Op")

_r._native_install(JzOp, "JzOp")

_r._native_install(Rotation, "Rotation")

_r._native_install(WignerD, "WignerD")

# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(JxBra, "JxBra")
_r._native_install(JxBraCoupled, "JxBraCoupled")
_r._native_install(JxKet, "JxKet")
_r._native_install(JxKetCoupled, "JxKetCoupled")
_r._native_install(JyBra, "JyBra")
_r._native_install(JyBraCoupled, "JyBraCoupled")
_r._native_install(JyKet, "JyKet")
_r._native_install(JyKetCoupled, "JyKetCoupled")
_r._native_install(JzBra, "JzBra")
_r._native_install(JzBraCoupled, "JzBraCoupled")
_r._native_install(JzKet, "JzKet")
_r._native_install(JzKetCoupled, "JzKetCoupled")
