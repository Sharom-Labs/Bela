"""Continuous transition matrices, including the diagonalization dispatch."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

GENERATORS = [
    "None",
    "Matrix([])",
    "Matrix([[0]])",
    "Matrix([[1]])",
    "Matrix([[-1,1],[2,-2]])",
    "Matrix([[0,0],[0,0]])",
    "Matrix([[-1,1],[0,-1]])",
    "Matrix([[-1,1,0],[1,-1,0],[0,1,-1]])",
    "Matrix([[S(-2),2,0],[0,-1,1],[Rational(3,2),Rational(3,2),-3]])",
    'MatrixSymbol("G",2,2)',
    "SparseMatrix([[-1,1],[2,-2]])",
    "ImmutableSparseMatrix([[-1,1],[2,-2]])",
    "S.Zero",
    'Symbol("g")',
]


def run(M, generator, call):
    stats = __import__(M.__name__ + ".stats", fromlist=["ContinuousMarkovChain"])
    ns = {
        name: getattr(M, name)
        for name in [
            "S",
            "Matrix",
            "MatrixSymbol",
            "Symbol",
            "Rational",
            "SparseMatrix",
            "ImmutableSparseMatrix",
        ]
    }
    G = eval(generator, ns)
    X = stats.ContinuousMarkovChain("X", None, M.Matrix([[-1, 1], [2, -2]]))
    try:
        value = X.transition_probabilities(G)
        if call and value is not None:
            value = value(M.Symbol("t", positive=True))
    except (ValueError, TypeError, AttributeError, NotImplementedError) as error:
        return type(error).__name__, str(error)
    return (
        re.sub(r", dummy_index=\d+", "", M.srepr(value))
        if value is not None
        else repr(value)
    )


@pytest.mark.parametrize("generator", GENERATORS)
@pytest.mark.parametrize("call", [False, True])
def test_markov_transition_matches_sympy(generator, call):
    assert run(sympy_bela, generator, call) == run(sympy, generator, call)


@pytest.mark.parametrize(
    "kind", ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"]
)
def test_markov_matrix_type_checks_match_sympy(kind):
    def build(M):
        stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
        matrix = getattr(M, kind)([[0, 1], [1, 0]])
        try:
            value = stats.DiscreteMarkovChain("X", None, matrix)
        except (ValueError, TypeError) as error:
            return type(error).__name__, str(error)
        return M.srepr(value)

    assert build(sympy_bela) == build(sympy)
