"""Markov matrix analysis compared with the live SymPy algorithms."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

MATRICES = [
    "[]",
    "[[1]]",
    "[[0]]",
    "[[1,0],[0,1]]",
    "[[0,1],[1,0]]",
    "[[S(1)/2,S(1)/2],[S(1)/3,S(2)/3]]",
    "[[1,0],[S(1)/2,S(1)/2]]",
    "[[0,0],[0,0]]",
    "[[0.5,0.5],[0.25,0.75]]",
    "[[a,1-a],[b,1-b]]",
    "[[0,1,0],[1,0,0],[1,0,0]]",
    "[[1,0,0],[0,1,0],[tau,1-tau,0]]",
    "[[1,0,0],[0,1,0],[S(1)/2,S(1)/4,S(1)/4]]",
    "[[S(1)/2,S(1)/2,0,0,0],[S(2)/5,S(1)/5,S(2)/5,0,0],[0,0,1,0,0],[0,0,S(1)/2,S(1)/2,0],[S(1)/2,0,0,0,S(1)/2]]",
]
METHODS = [
    "communication_classes()",
    "decompose()",
    "canonical_form()",
    "stationary_distribution()",
    "fixed_row_vector()",
    "limiting_distribution",
    "fundamental_matrix()",
    "absorbing_probabilities()",
    "is_regular()",
    "is_ergodic()",
    "is_absorbing_chain()",
    "is_absorbing_state(0)",
    "is_absorbing_state(-1)",
    "is_absorbing_state(100)",
]


def normalize(M, value):
    if isinstance(value, (tuple, list)):
        return [normalize(M, v) for v in value]
    if hasattr(value, "args"):
        return re.sub(r", dummy_index=\d+", "", M.srepr(value))
    return repr(value)


def run(M, matrix, method, continuous=False):
    ns = {name: getattr(M, name) for name in ["S", "Matrix", "MatrixSymbol", "Symbol"]}
    ns.update(
        a=M.Symbol("a"),
        b=M.Symbol("b"),
        tau=M.Symbol("tau"),
        n=M.Symbol("n", integer=True, nonnegative=True),
    )
    T = (
        eval("Matrix(" + matrix + ")", ns)
        if matrix.startswith("[")
        else eval(matrix, ns)
    )
    stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
    cls = stats.ContinuousMarkovChain if continuous else stats.DiscreteMarkovChain
    X = cls("X", None, T)
    try:
        value = eval("X." + method, {"X": X})
    except (
        ValueError,
        TypeError,
        IndexError,
        NotImplementedError,
        AttributeError,
    ) as error:
        return type(error).__name__, str(error)
    return normalize(M, value)


@pytest.mark.parametrize("matrix", MATRICES)
@pytest.mark.parametrize("method", METHODS)
def test_markov_matrix_analysis_matches_sympy(matrix, method):
    assert run(sympy_bela, matrix, method) == run(sympy, matrix, method)


@pytest.mark.parametrize("matrix", ["MatrixSymbol('T',2,2)", "MatrixSymbol('T',n,n)"])
@pytest.mark.parametrize(
    "method",
    [
        "stationary_distribution()",
        "stationary_distribution(True)",
        "communication_classes()",
        "decompose()",
        "canonical_form()",
    ],
)
def test_symbolic_markov_analysis_matches_sympy(matrix, method):
    assert run(sympy_bela, matrix, method) == run(sympy, matrix, method)


@pytest.mark.parametrize(
    "matrix",
    [
        "[[-2,2],[1,-1]]",
        "[[0,0],[0,0]]",
        "[[-1,1,0],[1,-2,1],[0,1,-1]]",
        "MatrixSymbol('G',2,2)",
    ],
)
def test_continuous_limiting_distribution_matches_sympy(matrix):
    assert run(sympy_bela, matrix, "limiting_distribution()", True) == run(
        sympy, matrix, "limiting_distribution()", True
    )


@pytest.mark.parametrize("continuous", [False, True])
@pytest.mark.parametrize(
    "code",
    [
        "X.expectation(V(1))",
        "X.expectation(V(1),Eq(V(0),0),evaluate=False)",
        "X.probability(Eq(V(1),0))",
        "X.probability(Eq(V(1),0),Eq(V(0),1),evaluate=False)",
        "X.index_set",
        "V(-1)",
    ],
)
def test_markov_insufficient_information_matches_sympy(continuous, code):
    def build(M):
        stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
        cls = stats.ContinuousMarkovChain if continuous else stats.DiscreteMarkovChain
        X = cls("X", None, M.Matrix([[-1, 1], [2, -2]]) if continuous else M.eye(2))
        V = lambda t: X(t) if continuous else X[t]
        try:
            value = eval(code, {"X": X, "V": V, "Eq": M.Eq})
        except (ValueError, TypeError, IndexError, NotImplementedError) as error:
            return type(error).__name__, str(error)
        return normalize(M, value)

    assert build(sympy_bela) == build(sympy)


def test_deprecated_absorbing_alias_matches_sympy():
    import warnings

    def build(M):
        stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
        X = stats.DiscreteMarkovChain(
            "X", None, M.Matrix([[1, 0], [M.S.Half, M.S.Half]])
        )
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            result = X.absorbing_probabilites()
        return normalize(M, result), [
            (type(w.message).__name__, str(w.message)) for w in caught
        ]

    assert build(sympy_bela) == build(sympy)
