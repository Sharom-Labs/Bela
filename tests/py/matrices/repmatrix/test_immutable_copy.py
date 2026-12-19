"""An immutable matrix's copy and as_immutable return the matrix itself."""

import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.matrices.immutable import ImmutableRepMatrix


def test_immutable_unbound_methods_retain_the_original_object():
    value = sympy_bela.ImmutableMatrix([[1, 2]])
    assert ImmutableRepMatrix.copy(value) is value
    assert ImmutableRepMatrix.as_immutable(value) is value
