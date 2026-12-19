"""kronecker.validate: accepted operands and the public error types."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.matrices.expressions.kronecker import validate


def test_validate_matrices_and_scalar_errors():
    assert validate() is None
    assert validate(s.MatrixSymbol("A", 2, 3), s.Matrix([[1]])) is None
    with pytest.raises(TypeError, match="Mix of Matrix and Scalar symbols"):
        validate(s.Integer(1))
    with pytest.raises(AttributeError, match="is_Matrix"):
        validate(1)
