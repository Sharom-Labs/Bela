"""The commutator: [A,B] = A*B - B*A."""

from sympy_bela import _physics_native as _qn
from sympy_bela.core import Mul, S  # noqa: F401 -- live globals of eval
from sympy_bela.core.expr import Expr
from sympy_bela.physics.quantum.qexpr import _r, _Registered

__all__ = ["Commutator"]


class Commutator(_Registered, Expr):
    """The standard commutator, in an unevaluated state."""

    _q_role = "Commutator"
    is_commutative = False

    def __new__(cls, A, B):
        return _qn.q_new(cls, (A, B))

    def _eval_expand_commutator(self, **hints):
        return _qn.q_call("expand_commutator", self)


_r._q_register(Commutator)


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(Commutator, "quantum.Commutator")
