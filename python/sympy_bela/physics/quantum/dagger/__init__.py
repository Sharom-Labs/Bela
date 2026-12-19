"""Hermitian conjugation."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.basic import Basic
from sympy_bela.functions.elementary.complexes import adjoint

__all__ = ["Dagger"]


class Dagger(adjoint):
    """General Hermitian conjugate operation (SymPy's ``adjoint``, renamed:
    an ``adjoint`` comes back as a ``Dagger``)."""

    __slots__ = ()

    @property
    def kind(self):
        return self.args[0].kind

    def __new__(cls, arg, evaluate=True):
        # Objects that aren't expressions (numpy and scipy matrices) take
        # their own conjugate transpose.
        if evaluate and not isinstance(arg, Basic):
            if hasattr(arg, "adjoint"):
                return arg.adjoint()
            if hasattr(arg, "conjugate") and hasattr(arg, "transpose"):
                return arg.conjugate().transpose()
        return _qn.q_call("dagger" if evaluate else "dagger_raw", arg)


_r._register_more({"adjoint": Dagger})
# As SymPy's does: `adjoint` is named `Dagger` once this is imported (the
# engine knows its classes by identity, so it stays the adjoint).
adjoint.__name__ = "Dagger"
_qn.q_dagger_loaded()
