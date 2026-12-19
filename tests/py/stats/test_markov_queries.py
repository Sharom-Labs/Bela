"""Conditional Markov queries against live SymPy, including errors/forms."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CODES = [
    "P(Eq(V(1),0),Eq(V(0),1))",
    "P(Eq(V(3),1),Eq(V(1),0))",
    "P(Eq(V(1),1),Eq(V(3),0))",
    "P(Eq(V(1),0),True)",
    "P(Eq(V(1),0),Eq(V(0),0),evaluate=False)",
    "E(V(2),Eq(V(0),1))",
    "E(V(2)**2,Eq(V(0),1))",
    "E(V(1),Eq(V(0),9))",
    "E(V(0),Eq(V(1),1))",
    "P(Eq(V(1),0),Eq(V(0),9))",
    "P(Eq(V(1),0),Eq(V(0),Rational(1,2)))",
    "P(Eq(V(1),1),Eq(Probability(Eq(V(0),0)),S.Half))",
    "P(Eq(V(0),1),Eq(Probability(Eq(V(0),0)),S.Half))",
    "P(And(Eq(V(1),0),Eq(V(2),1)),Eq(V(0),0))",
    "P(Or(Eq(V(1),0),Eq(V(2),1)),Eq(V(0),0))",
    "P(And(Eq(V(1),0),Ne(V(2),1)),Eq(V(0),0))",
    "P(And(Gt(V(1),0),Eq(V(2),1)),Eq(V(0),0))",
    "P(Eq(V(a),b),Eq(V(c),d))",
    "P(Ne(V(a),b),Eq(V(c),d))",
    "P(Gt(V(a),b),Eq(V(c),d))",
]
for relation in ["Eq", "Ne", "Lt", "Le", "Gt", "Ge"]:
    CODES += [
        f"P({relation}(V(3),1),Eq(V(0),0))",
        f"P({relation}(V(3),V(1)),Eq(V(0),0))",
        f"P({relation}(V(1),V(3)),Eq(V(0),0))",
    ]


def normalize(M, value):
    return (
        re.sub(r", dummy_index=\d+", "", M.srepr(value))
        if hasattr(value, "args")
        else repr(value)
    )


def run(M, code, continuous=False, symbolic=False, named=False):
    stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
    ns = {
        name: getattr(M, name)
        for name in [
            "S",
            "Matrix",
            "MatrixSymbol",
            "Eq",
            "Ne",
            "Lt",
            "Le",
            "Gt",
            "Ge",
            "And",
            "Or",
            "Rational",
            "Symbol",
        ]
    }
    ns.update(
        {
            name: getattr(stats, name)
            for name in [
                "P",
                "E",
                "Probability",
                "TransitionMatrixOf",
                "GeneratorMatrixOf",
                "StochasticStateSpaceOf",
            ]
        }
    )
    ns.update(dict(zip(["a", "b", "c", "d"], M.symbols("a b c d"))))
    cls = stats.ContinuousMarkovChain if continuous else stats.DiscreteMarkovChain
    matrix = (
        M.MatrixSymbol("T", 2, 2)
        if symbolic
        else M.Matrix([[-1, 1], [2, -2]])
        if continuous
        else M.Matrix([[M.S.Half, M.S.Half], [M.Rational(1, 3), M.Rational(2, 3)]])
    )
    labels = M.symbols("foo bar") if named else None
    X = cls("X", labels, matrix)
    ns.update(X=X, V=lambda t: X(t) if continuous else X[t])
    if named:
        ns.update(foo=labels[0], bar=labels[1])
    try:
        value = eval(code, ns)
    except (
        ValueError,
        TypeError,
        IndexError,
        KeyError,
        AttributeError,
        NotImplementedError,
    ) as error:
        return type(error).__name__, str(error)
    return normalize(M, value)


@pytest.mark.parametrize("continuous", [False, True])
@pytest.mark.parametrize("code", CODES)
def test_markov_queries_match_sympy(continuous, code):
    assert run(sympy_bela, code, continuous) == run(sympy, code, continuous)


@pytest.mark.parametrize(
    "code",
    [
        "P(Eq(V(2),1),Eq(V(0),0))",
        "P(Eq(V(2),bar),Eq(V(0),foo))",
        "E(V(2),Eq(V(0),foo))",
    ],
)
@pytest.mark.parametrize("continuous", [False, True])
def test_named_markov_queries_match_sympy(code, continuous):
    assert run(sympy_bela, code, continuous, named=True) == run(
        sympy, code, continuous, named=True
    )


@pytest.mark.parametrize(
    "code",
    [
        "P(Eq(V(1),1),Eq(V(0),0))",
        "P(Eq(V(2),1),Eq(V(0),0))",
        "E(V(2),Eq(V(0),0))",
    ],
)
def test_symbolic_matrix_markov_queries_match_sympy(code):
    assert run(sympy_bela, code, symbolic=True) == run(sympy, code, symbolic=True)


@pytest.mark.parametrize(
    "code",
    [
        "P(Eq(V(1),1),Eq(V(0),0))",
        "P(Eq(V(a),b),Eq(V(c),d))",
    ],
)
def test_symbolic_generator_query_errors_match_sympy(code):
    assert run(sympy_bela, code, True, True) == run(sympy, code, True, True)


def test_markov_keyerror_preserves_expression_payload():
    def build(M):
        stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
        X = stats.DiscreteMarkovChain("X", None, M.eye(2))
        try:
            return normalize(
                M,
                stats.P(
                    M.Eq(X[0], 1), M.Eq(stats.Probability(M.Eq(X[0], 0)), M.S.Half)
                ),
            )
        except KeyError as error:
            return normalize(M, error.args[0]), str(error)

    assert build(sympy_bela) == build(sympy)


@pytest.mark.parametrize("kind", ["ImmutableMatrix", "ImmutableSparseMatrix"])
def test_stationary_condition_set_substitution_matches_sympy(kind):
    def build(M):
        stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
        T = M.MatrixSymbol("T", 2, 2)
        Q = getattr(M, kind)([[M.S.Half, M.S.Half], [M.S.Half, M.S.Half]])
        w = M.ImmutableMatrix([[M.S.Half, M.S.Half]])
        condition = stats.DiscreteMarkovChain("X", None, T).stationary_distribution(
            True
        )
        replaced = condition.subs(T, Q)
        membership = replaced.contains(w)
        return (
            Q._diff_wrt,
            normalize(M, replaced),
            normalize(M, membership),
            normalize(M, membership.doit()),
        )

    assert build(sympy_bela) == build(sympy)
