"""Live basic-root bindings, arithmetic slots and declaring-series branches."""

import importlib
from types import SimpleNamespace

import pytest
from compat_imports import import_compat


def owner(library, series):
    return getattr(
        importlib.import_module(f"{library}.liealgebras.type_{series.lower()}"),
        "Type" + series,
    )


def outcome(call):
    try:
        return call()
    except Exception as error:  # noqa: BLE001 — compare source exceptions
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "series,rank", [("A", 3), ("B", 3), ("C", 3), ("D", 4), ("E", 6), ("F", 4)]
)
@pytest.mark.parametrize("i", [0, 1, 2, 3, 4, 7, 8, -1, True, 1.0, 2.5, 10**100])
def test_simple_root_reference_branches(series, rank, i):
    def call(library):
        return owner(library, series)(rank).simple_root(i)

    assert outcome(lambda: call("sympy_bela")) == outcome(lambda: call("sympy"))


@pytest.mark.parametrize("series", ["A", "B", "C", "D", "E", "F"])
def test_simple_root_native_binding_keeps_actual_receiver(series):
    def run(library):
        other = owner(library, "A")(5)
        fake = SimpleNamespace(n=4, basic_root=other.basic_root)
        return owner(library, series).simple_root(fake, 3 if series == "E" else 1)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("series", list("ABCDEF"))
@pytest.mark.parametrize("rank", [-2, 0, True, 2.5])
@pytest.mark.parametrize("i", [1, 10**100])
def test_simple_root_mutated_fields(series, rank, i):
    def run(library):
        value = owner(library, series)(
            6 if series == "E" else 4 if series in "DF" else 3
        )
        value.n = rank
        value.series = "changed"
        return value.simple_root(i)

    assert outcome(lambda: run("sympy_bela")) == outcome(lambda: run("sympy"))


@pytest.mark.parametrize("series", list("ABCDEF"))
@pytest.mark.parametrize("index", [None, "x", float("nan"), float("inf")])
def test_simple_root_noninteger_runtime_inputs(series, index):
    def run(library):
        value = owner(library, series)(
            6 if series == "E" else 4 if series in "DF" else 3
        )
        return value.simple_root(index)

    assert outcome(lambda: run("sympy_bela")) == outcome(lambda: run("sympy"))


@pytest.mark.parametrize("series", list("ABCDEF"))
def test_simple_root_does_not_iterate_an_invalid_tuple_index(series):
    class IndexTuple(tuple):
        def __iter__(self):
            raise AssertionError("Source never iterates this index")

    def run(library):
        value = owner(library, series)(
            6 if series == "E" else 4 if series in "DF" else 3
        )
        return value.simple_root(IndexTuple())

    assert outcome(lambda: run("sympy_bela")) == outcome(lambda: run("sympy"))


@pytest.mark.parametrize("series", list("ABCDEF"))
@pytest.mark.parametrize("expression", ["Integer(1)", "Rational(3, 2)", "Symbol('i')"])
def test_simple_root_engine_expression_indices(series, expression):
    def run(library):
        module = import_compat(library)
        index = eval(
            expression,
            {
                "Integer": module.Integer,
                "Rational": module.Rational,
                "Symbol": module.Symbol,
            },
        )
        value = owner(library, series)(
            6 if series == "E" else 4 if series in "DF" else 3
        )
        return value.simple_root(index)

    assert outcome(lambda: run("sympy_bela")) == outcome(lambda: run("sympy"))
