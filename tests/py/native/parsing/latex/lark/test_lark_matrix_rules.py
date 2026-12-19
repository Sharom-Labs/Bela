"""Matrix marks preserve alias/class semantics without reading token positions."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

Token = pytest.importorskip("lark").Token


def transformer(lib):
    return importlib.import_module(
        f"{lib.__name__}.parsing.latex.lark.transformer"
    ).TransformToSymPyExpr()


@pytest.mark.parametrize("evaluate", [True, False])
@pytest.mark.parametrize("matrix_name", ["Matrix", "SparseMatrix", "ImmutableMatrix"])
def test_matrix_star_doit_retains_result_class(matrix_name, evaluate):
    def call(lib):
        with lib.evaluate(evaluate):
            matrix = getattr(lib, matrix_name)([[1, 2], [3, 4]])
            result = transformer(lib).superscript([matrix, "^", Token("STARS", "**")])
            return type(result).__name__, str(result)

    assert call(sympy_bela) == call(sympy)


def test_even_prime_returns_input():
    matrix = sympy_bela.Matrix([[1, 2], [3, 4]])
    value = transformer(sympy_bela)
    assert value.matrix_prime([matrix, Token("PRIMES", "''")]) == matrix
    assert value.superscript([matrix, "^", Token("PRIMES", "''")]) == matrix


def test_log_and_prime_superscript():
    x = sympy_bela.Symbol("x")
    result = transformer(sympy_bela).log([Token("FUNC_LN", "ln"), x])
    assert result == sympy_bela.log(x)
    a = sympy_bela.MatrixSymbol("A", 2, 2)
    result = transformer(sympy_bela).superscript([a, "^", Token("PRIMES", "'")])
    assert str(result) == "A.T"


def test_determinant_and_trace():
    matrix = sympy_bela.Matrix([[1, 2], [3, 4]])
    value = transformer(sympy_bela)
    assert value.determinant(["det", matrix]) == -2
    assert str(value.trace(["trace", matrix])) == "Trace(Matrix([\n[1, 2],\n[3, 4]]))"
