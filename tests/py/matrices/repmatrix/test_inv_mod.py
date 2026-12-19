"""``inv_mod``: the non-invertible error and the result class."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_matrixbase_retains_noninvertible_error_export(lib):
    module = importlib.import_module(lib.__name__ + ".matrices.matrixbase")
    assert (
        module.NonInvertibleMatrixError
        is lib.matrices.exceptions.NonInvertibleMatrixError
    )
    with pytest.raises(module.NonInvertibleMatrixError):
        lib.Matrix([[0]]).inv_mod(5)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_inverse_return_is_mutable_not_the_immutable_receiver(lib):
    original = lib.ImmutableMatrix([[1, 2], [3, 4]])
    inverse = original.inv_mod(5)
    assert type(inverse) is lib.MutableDenseMatrix
    inverse[0, 0] = 9
    assert original[0, 0] == 1
