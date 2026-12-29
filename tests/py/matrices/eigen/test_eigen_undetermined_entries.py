"""A function without a value is an entry like any other unknown constant."""

import pytest
import sympy_bela.sympy as sp

b = sp.besselj(0, sp.nan)


@pytest.mark.parametrize("entry", [b, sp.exp(b), sp.gamma(sp.zoo)])
def test_eigenvectors(entry):
    matrix = sp.Matrix([[1, entry], [0, 2]])
    vectors = {value: basis for value, _, basis in matrix.eigenvects()}
    assert vectors == {1: [sp.Matrix([1, 0])], 2: [sp.Matrix([entry, 1])]}
    assert matrix.is_diagonalizable()
    p, d = matrix.diagonalize()
    assert p == sp.Matrix([[1, entry], [0, 1]])
    assert d == sp.diag(1, 2)


def test_eigenvalue_without_a_value():
    matrix = sp.Matrix([[b, 1], [0, 2]])
    values = {value: basis for value, _, basis in matrix.eigenvects()}
    assert values == {b: [sp.Matrix([1, 0])], 2: [sp.Matrix([-1 / (b - 2), 1])]}


def test_nan_entry_is_refused():
    with pytest.raises(sp.PolynomialError, match="for nan"):
        sp.Matrix([[1, sp.nan], [0, 2]]).eigenvects()


def test_floats_need_values():
    matrix = sp.Matrix([[1.5, b], [0, 2]])
    for method in ("eigenvects", "eigenvals", "diagonalize"):
        with pytest.raises(ValueError, match="cannot decide"):
            getattr(matrix, method)()
