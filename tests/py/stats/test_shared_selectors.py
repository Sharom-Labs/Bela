"""Stateful iteration, tuple indexing and opaque records are runtime data."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_rs_swap_consumes_entire_right_iterator(library):
    s = import_compat(library)
    rv = importlib.import_module(library + ".stats.rv")

    class Record:
        def __init__(self, name):
            self.symbol = s.Symbol(name)

    a, b = Record("a"), Record("b")
    aa, bb = Record("a"), Record("b")
    right = iter([aa, bb])
    with pytest.raises(IndexError, match="list index out of range"):
        rv.rs_swap([a, b], right)
    assert list(right) == []


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_rs_swap_preserves_record_identity_and_first_match(library):
    s = import_compat(library)
    rv = importlib.import_module(library + ".stats.rv")

    class Record:
        def __init__(self, name):
            self.symbol = s.Symbol(name)

    a = Record("a")
    b, c = Record("a"), Record("a")
    result = rv.rs_swap([a, a], [b, c])
    assert len(result) == 1
    assert next(iter(result)) is a
    assert result[a] is b


@pytest.mark.parametrize(
    "index",
    [
        slice(None),
        slice(None, None, -1),
        slice(-100, 100, 2),
        slice(None, None, 0),
        2**80,
        -(2**80),
        0.5,
    ],
)
def test_component_tuple_protocol(index):
    results = []
    for library in ("sympy", "sympy_bela"):
        st = importlib.import_module(library + ".stats")
        space = st.pspace(st.MultivariateNormal("j", [0, 0], [[1, 0], [0, 1]]))
        try:
            result = space.component_domain(index)
            results.append((type(result).__name__, str(result)))
        except (IndexError, TypeError, ValueError) as error:
            results.append((type(error).__name__, str(error)))
    assert results[0] == results[1]
