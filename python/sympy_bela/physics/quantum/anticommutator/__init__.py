"""The anti-commutator: ``{A,B} = A*B + B*A``."""

from sympy_bela import _physics_native as _qn
from sympy_bela.core import Integer, Mul, S  # noqa: F401 -- live globals of eval
from sympy_bela.core.expr import Expr
from sympy_bela.physics.quantum.qexpr import _r, _Registered

__all__ = ["AntiCommutator"]


class AntiCommutator(_Registered, Expr):
    """The standard anticommutator, in an unevaluated state."""

    _q_role = "AntiCommutator"
    is_commutative = False

    def __new__(cls, A, B):
        return _qn.q_new(cls, (A, B))


_r._q_register(AntiCommutator)


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(AntiCommutator, "AntiCommutator")
