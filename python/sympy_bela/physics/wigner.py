"""Wigner, Clebsch-Gordan, Racah and Gaunt coefficients; the algorithms
are native Rust."""

# Publish the shared callables before loading quantum's package: cg imports
# these bindings while that package (and sometimes this module) is initializing.
import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.function import Function

wigner_3j = _r._native_function("wigner_3j", _sys.modules[__name__])
clebsch_gordan = _r._native_function("clebsch_gordan", _sys.modules[__name__])
wigner_6j = _r._native_function("wigner_6j", _sys.modules[__name__])


wigner_9j = _r._native_function("wigner_9j", _sys.modules[__name__])


from sympy_bela.physics.quantum.qexpr import _Registered

__all__ = [  # noqa: RUF022 - source order
    "clebsch_gordan",
    "wigner_3j",
    "wigner_6j",
    "wigner_9j",
    "racah",
    "gaunt",
    "real_gaunt",
    "wigner_d_small",
    "wigner_d",
    "dot_rot_grad_Ynm",
    "Wigner3j",
]


_wigner_class_key = _r._native_function("_wigner_class_key", _sys.modules[__name__])


class Wigner3j(_Registered, Function):
    """``Wigner3j(j_1, j_2, j_3, m_1, m_2, m_3)`` unevaluated; ``doit``
    evaluates it when all its arguments are numbers."""

    _q_role = "Wigner3jFn"
    class_key = classmethod(_wigner_class_key)
    is_commutative = True
    is_Function = True

    def __new__(cls, *args):
        return _qn.q_new(cls, args)


dot_rot_grad_Ynm = _r._native_function("dot_rot_grad_Ynm", _sys.modules[__name__])


racah = _r._native_function("racah", _sys.modules[__name__])
gaunt = _r._native_function("gaunt", _sys.modules[__name__])
real_gaunt = _r._native_function("real_gaunt", _sys.modules[__name__])
wigner_d_small = _r._native_function("wigner_d_small", _sys.modules[__name__])
wigner_d = _r._native_function("wigner_d", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(Wigner3j, "Wigner3jFn")
