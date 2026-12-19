"""Independently check the retained diagonal-contraction correction."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_diagonal_contraction_values(library):
    s = import_compat(library)
    a = importlib.import_module(library + ".tensor.array.expressions.array_expressions")
    X, Y = a.ArraySymbol("X", (2, 2)), a.ArraySymbol("Y", (2, 2))
    expr = a.ArrayContraction(
        a.ArrayDiagonal(a.ArrayTensorProduct(X, Y), (0, 2)), (0, 1)
    )
    expected = s.ImmutableDenseNDimArray(
        [sum(X[i, j] * Y[i, j] for j in range(2)) for i in range(2)]
    )
    assert expr.as_explicit() == expected
    if library == "sympy":
        with pytest.raises(
            TypeError, match="missing 1 required positional argument: 'rank'"
        ):
            expr.flatten_contraction_of_diagonal()
    else:
        result = expr.flatten_contraction_of_diagonal()
        assert result.shape == expr.shape
        assert result.as_explicit() == expected
