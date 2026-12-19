"""Retained arguments and item callbacks, rather than Expr-only indexing."""

import importlib

import pytest


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("method,position", [("get_state", 0), ("get_prob", 1)])
@pytest.mark.parametrize("index", [0, -1, True, slice(None), slice(None, None, -1)])
def test_density_builtin_and_slice_item_identity(library, method, position, index):
    density = importlib.import_module(library + ".physics.quantum.density").Density
    marker_a, marker_b = object(), object()

    class Receiver:
        def __init__(self):
            self.args = [(marker_a, marker_b), (marker_b, marker_a)]

    receiver = Receiver()
    expected = receiver.args[index][position]
    assert getattr(density, method)(receiver, index) is expected


@pytest.mark.parametrize("method", ["get_state", "get_prob"])
@pytest.mark.parametrize(
    "index", [10**100, -(10**100), 5, 0.5, None, slice(None, None, 0)]
)
def test_density_index_exception_types_and_messages(method, index):
    def run(library):
        density = importlib.import_module(library + ".physics.quantum.density").Density

        class Receiver:
            def __init__(self):
                self.args = [(1, 2)]

        try:
            getattr(density, method)(Receiver(), index)
        except (TypeError, IndexError, ValueError) as error:
            return type(error).__name__, str(error)
        raise AssertionError("expected indexing error")

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "word",
    ["", "ababcabab", [], [1, 2, 1, 2, 1], (1, 1, 1, 1), [b"a", b"b", b"a", b"b"]],
)
def test_kmp_builtin_sequences(word):
    def run(library):
        return importlib.import_module(
            library + ".physics.quantum.circuitutils"
        ).kmp_table(word)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_kmp_does_not_replace_operator_equality_with_identity(library):
    kmp = importlib.import_module(library + ".physics.quantum.circuitutils").kmp_table
    events = []

    class Truth:
        def __bool__(self):
            events.append("bool")
            return False

    class Item:
        def __eq__(self, other):
            assert other is self
            events.append("eq")
            return Truth()

    item = Item()
    assert kmp([item, item, item]) == [-1, 0, 0]
    assert events == ["eq", "bool"]
    nan = float("nan")
    assert kmp([nan, nan, nan]) == [-1, 0, 0]
