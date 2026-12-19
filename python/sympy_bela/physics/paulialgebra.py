"""The Pauli algebra: a symbol class shell; the product rule and powers
are native Rust."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.symbol import Symbol

_pauli = _r._native_function("_pauli", _sys.modules[__name__])

__all__ = ["evaluate_pauli_product"]


class Pauli(Symbol):
    __slots__ = ()

    def __new__(cls, i, label="sigma"):
        if i not in [1, 2, 3]:
            raise IndexError("Invalid Pauli index")
        name = "%s%d" % (label, i)  # noqa: UP031 - source format
        return Symbol.__new__(cls, name, commutative=False, hermitian=True)

    i = property(lambda self: _pauli("i", self))
    label = property(lambda self: _pauli("label", self))

    def __getnewargs_ex__(self):
        return (self.i, self.label), {}

    def __mul__(self, other):
        product = _pauli("mul", self, other) if isinstance(other, Pauli) else None
        return super().__mul__(other) if product is None else product

    def _eval_power(b, e):
        return _pauli("power", b, e)


import sympy_bela.physics.quantum.tensorproduct  # noqa: F401 - TensorProduct registry

_pauli_new = _r._native_function("_pauli_new", _sys.modules[__name__])
evaluate_pauli_product = _r._native_function(
    "evaluate_pauli_product", _sys.modules[__name__]
)
