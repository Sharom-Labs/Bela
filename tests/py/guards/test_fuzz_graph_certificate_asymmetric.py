"""Continuous fuzz seed 7 case 119 and seed 219 case 197: a graph certificate
of an adjacency list that names an edge in only one direction (#104)."""

import contextlib

import pytest
import sympy_bela.sympy.combinatorics.testutil as subject
from hypothesis import given
from hypothesis import strategies as st

GRAPHS = [
    # One-directional 1-2 edge: vertex 2 gets more indices than vertex 0.
    (
        {
            0: [2, 3, 7],
            1: [4, 5, 2],
            2: [0, 4, 6],
            3: [0, 6, 7],
            4: [1, 2, 5],
            5: [1, 4, 6],
            6: [2, 3, 5],
            7: [0, 1, 3],
        },
        IndexError,
    ),
    (
        {
            0: [2, 1, 7],
            1: [4, 5, 7],
            2: [0, 4, 6],
            3: [0, 6, 7],
            4: [1, 4, 5],
            5: [1, 4, 6],
            6: [2, 3, 5],
            7: [0, 1, 3],
        },
        None,
    ),
    # An edge counted once: the index-count assertion fails.
    ({0: [1], 1: []}, AssertionError),
    # A neighbour that is not a vertex, and vertex labels that are not 0..n-1.
    ({0: [5], 1: [0]}, IndexError),
    ({0: [2], 2: [0]}, IndexError),
    ({}, IndexError),
]


def _outcome(module, graph):
    try:
        return ["ok", list(module.graph_certificate(graph))]
    except Exception as e:  # noqa: BLE001 - compare exception types
        return ["err", type(e).__name__]


def _reference(stored_sympy_reference, graph):
    def compute():
        import sympy.combinatorics.testutil as reference

        return _outcome(reference, graph)

    return stored_sympy_reference(
        "graph_certificate(graph): ['ok', list(certificate)] or ['err', exception class]",
        {"graph": [[v, list(n)] for v, n in graph.items()]},
        compute,
    )


@pytest.mark.parametrize("graph,error", GRAPHS)
def test_malformed_graph_matches_the_reference(graph, error, stored_sympy_reference):
    expected = _reference(stored_sympy_reference, graph)
    assert _outcome(subject, graph) == expected
    if error is not None:
        assert expected == ["err", error.__name__]


def test_valid_graphs_keep_their_certificate(stored_sympy_reference):
    gr1 = {
        0: [1, 2, 3, 5],
        1: [0, 2, 4],
        2: [0, 1, 3, 4],
        3: [0, 2, 4],
        4: [1, 2, 3, 5],
        5: [0, 4],
    }
    gr2 = {
        0: [1, 5],
        1: [0, 2, 3, 4],
        2: [1, 3, 5],
        3: [1, 2, 4, 5],
        4: [1, 3, 5],
        5: [0, 2, 3, 4],
    }
    c1 = subject.graph_certificate(gr1)
    assert ["ok", list(c1)] == _reference(stored_sympy_reference, gr1)
    assert c1 == subject.graph_certificate(gr2)


@given(
    st.dictionaries(
        st.integers(-2, 6), st.lists(st.integers(-2, 6), max_size=4), max_size=6
    )
)
def test_any_adjacency_dict_returns_or_raises_an_ordinary_error(graph):
    # A Rust panic surfaces as a BaseException that `except Exception` misses.
    with contextlib.suppress(Exception):
        subject.graph_certificate(graph)


@st.composite
def relabelled_graphs(draw):
    # Connected graphs: a random tree plus extra edges. An isolated vertex
    # raises IndexError, as it does in SymPy.
    n = draw(st.integers(2, 6))
    edges = {(draw(st.integers(0, v - 1)), v) for v in range(1, n)}
    pairs = [(i, j) for i in range(n) for j in range(i + 1, n)]
    edges |= set(draw(st.lists(st.sampled_from(pairs), unique=True)))
    perm = draw(st.permutations(range(n)))
    graph = {v: [] for v in range(n)}
    image = {v: [] for v in range(n)}
    for i, j in sorted(edges):
        graph[i].append(j)
        graph[j].append(i)
        image[perm[i]].append(perm[j])
        image[perm[j]].append(perm[i])
    return graph, image


@given(relabelled_graphs())
def test_certificate_is_invariant_under_relabelling(graphs):
    graph, image = graphs
    assert subject.graph_certificate(graph) == subject.graph_certificate(image)
