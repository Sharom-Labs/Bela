"""Symbolic inner product."""

from sympy_bela import _physics_native as _qn
from sympy_bela.core.expr import Expr
from sympy_bela.core.kind import NumberKind
from sympy_bela.physics.quantum.qexpr import _r, _Registered

__all__ = ["InnerProduct"]


class InnerProduct(_Registered, Expr):
    """An unevaluated inner product between a Bra and a Ket."""

    _q_role = "InnerProduct"
    kind = NumberKind
    is_complex = True

    def __new__(cls, bra, ket):
        return _qn.q_new(cls, (bra, ket))

    @property
    def bra(self):
        return self.args[0]

    @property
    def ket(self):
        return self.args[1]


_r._q_register(InnerProduct)

import sympy_bela._sympy_bela as _r

_r._native_install(InnerProduct, "InnerProduct")
