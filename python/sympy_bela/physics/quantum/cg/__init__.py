"""Clebsch-Gordan coefficients and Wigner symbols: class shells over the
Rust core (evaluation, printing and ``cg_simp`` are native)."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.expr import Expr
from sympy_bela.physics.quantum.qexpr import _Registered
from sympy_bela.physics.wigner import clebsch_gordan, wigner_3j, wigner_6j, wigner_9j  # noqa: F401 - live operation bindings

# Identity anchor for the not-yet-migrated standalone precision wrapper.
# The shared coefficient kernel uses Rust for this default, calling Python
# only for an actual user replacement of the public module binding.
_wigner_9j_default = wigner_9j

__all__ = ["CG", "Wigner3j", "Wigner6j", "Wigner9j", "cg_simp"]


class _Coefficient(_Registered, Expr):
    is_commutative = True

    @property
    def is_symbolic(self):
        return not all(arg.is_number for arg in self.args)


def _args(names):
    return property(lambda self: self.args[names])


class Wigner3j(_Coefficient):
    """Class for the Wigner-3j symbols."""

    _q_role = "Wigner3j"

    def __new__(cls, j1, m1, j2, m2, j3, m3):
        return _qn.q_new(cls, (j1, m1, j2, m2, j3, m3))

    j1, m1, j2, m2, j3, m3 = (_args(i) for i in range(6))


class CG(Wigner3j):
    """Class for Clebsch-Gordan coefficient."""

    _q_role = "CG"
    precedence = 59  # PRECEDENCE["Pow"] - 1


class Wigner6j(_Coefficient):
    """Class for the Wigner-6j symbols."""

    _q_role = "Wigner6j"

    def __new__(cls, j1, j2, j12, j3, j, j23):
        return _qn.q_new(cls, (j1, j2, j12, j3, j, j23))

    j1, j2, j12, j3, j, j23 = (_args(i) for i in range(6))


class Wigner9j(_Coefficient):
    """Class for the Wigner-9j symbols."""

    _q_role = "Wigner9j"

    def __new__(cls, j1, j2, j12, j3, j4, j34, j13, j24, j):
        return _qn.q_new(cls, (j1, j2, j12, j3, j4, j34, j13, j24, j))

    j1, j2, j12, j3, j4, j34, j13, j24, j = (_args(i) for i in range(9))


for _cls in (CG, Wigner3j, Wigner6j):
    _r._native_install(_cls, _cls.__name__)
del _cls

_r._native_install(Wigner9j, "Wigner9j")

import sys as _sys

cg_simp = _r._native_function("cg_simp", _sys.modules[__name__])
