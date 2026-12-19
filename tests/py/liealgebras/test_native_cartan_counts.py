"""Declaring-method counts, mutable rank and real equality protocols."""

import importlib

import pytest
from compat_imports import import_compat


def cartan(lib, series):
    cls = getattr(
        importlib.import_module(f"{lib}.liealgebras.type_{series.lower()}"),
        f"Type{series}",
    )
    return cls({"A": 3, "B": 3, "C": 3, "D": 4, "E": 6, "F": 4, "G": 2}[series])


@pytest.mark.parametrize("series", "EFG")
def test_exceptional_dimensions_ignore_receiver(series):
    for lib in ["sympy", "sympy_bela"]:
        obj = cartan(lib, series)
        cls = type(obj)
        expected = {"E": 8, "F": 4, "G": 3}[series]
        obj.n = None
        obj.series = "changed"
        assert obj.dimension() == expected
        assert cls.dimension(None) == expected


@pytest.mark.parametrize("series", "FG")
@pytest.mark.parametrize("method", ["basis", "roots"])
def test_fixed_counts_ignore_receiver(series, method):
    expected = {"F": {"basis": 52, "roots": 48}, "G": {"basis": 14, "roots": 12}}[
        series
    ][method]
    for lib in ["sympy", "sympy_bela"]:
        obj = cartan(lib, series)
        obj.n = None
        obj.series = "changed"
        assert getattr(obj, method)() == expected
        assert getattr(type(obj), method)(None) == expected


@pytest.mark.parametrize("method", ["basis", "roots"])
@pytest.mark.parametrize("rank", [6, 7, 8, 5, -1, 6.0, True, None, "6", [], (6,)])
def test_exceptional_mutated_rank(method, rank):
    results = []
    for lib in ["sympy", "sympy_bela"]:
        obj = cartan(lib, "E")
        obj.n = rank
        obj.series = "changed"
        results.append(getattr(obj, method)())
    assert results[0] == results[1]


CLASSICAL = [("A", "dimension"), ("A", "roots"), ("D", "roots"), ("C", "basis")]
CLASSICAL += [
    ("A", "basis"),
    ("B", "basis"),
    ("D", "basis"),
    ("B", "roots"),
    ("C", "roots"),
]
CLASSICAL += [(series, "lie_algebra") for series in "ABCD"]


@pytest.mark.parametrize("series,method", CLASSICAL)
@pytest.mark.parametrize(
    "kind",
    [
        "negative",
        "zero",
        "large",
        "float",
        "bool",
        "symbol",
        "integer",
        "float_expr",
        "negative_infinity",
        "positive_infinity",
        "nan",
        "string",
        "list",
    ],
)
def test_classical_live_scalar_formulas(series, method, kind):
    def run(lib):
        module = import_compat(lib)
        rank = {
            "negative": -3,
            "zero": 0,
            "large": 10**60,
            "float": 3.5,
            "bool": True,
            "symbol": module.Symbol("n"),
            "integer": module.Integer(4),
            "float_expr": module.Float(4),
            "negative_infinity": float("-inf"),
            "positive_infinity": float("inf"),
            "nan": float("nan"),
            "string": "x",
            "list": [1],
        }[kind]
        obj = cartan(lib, series)
        obj.n = rank
        obj.series = "ignored by declaring method"
        try:
            result = getattr(obj, method)()
        except (TypeError, ValueError, NotImplementedError) as exc:
            return "error", type(exc).__name__, str(exc)
        return "ok", type(result).__name__, str(result)

    assert run("sympy") == run("sympy_bela")


def test_g_diagram_ignores_receiver_fields():
    import importlib

    class Unreadable:
        @property
        def n(self):
            raise AssertionError("fixed diagram must not read n")

    for library in ("sympy", "sympy_bela"):
        cls = importlib.import_module(library + ".liealgebras.type_g").TypeG
        assert cls.dynkin_diagram(Unreadable()) == "0≡<≡0\n1   2"


@pytest.mark.parametrize("index", [1, 2, 0, -7, 1.0, "1"])
def test_g_simple_root_index_semantics(index):
    import importlib

    expected = [0, 1, -1] if index == 1 else [1, -2, 1]
    for library in ("sympy", "sympy_bela"):
        cls = importlib.import_module(library + ".liealgebras.type_g").TypeG
        assert cls.simple_root(None, index) == expected


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_g_positive_roots_are_fresh(library):
    import importlib

    cls = importlib.import_module(library + ".liealgebras.type_g").TypeG
    roots = cls.positive_roots(None)
    roots[1][0] = 99
    roots[7] = []
    fresh = cls.positive_roots(None)
    assert len(fresh) == 6
    assert fresh[1] == [0, 1, -1]


@pytest.mark.parametrize(
    "series,method", [("A", "basis"), ("B", "basis"), ("D", "basis")]
)
@pytest.mark.parametrize("rank", [10**400, 1e200])
def test_large_scalar_overflow_messages(series, method, rank):
    def run(library):
        value = cartan(library, series)
        value.n = rank
        try:
            result = getattr(value, method)()
        except OverflowError as error:
            return "error", str(error)
        return "ok", type(result).__name__, str(result)

    assert run("sympy") == run("sympy_bela")
