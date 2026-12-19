"""heurisch derivative helpers (BesselTable, DiffCache): signatures, table and
cache contents vs SymPy."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


def module(lib):
    return importlib.import_module(f"{lib}.integrals.heurisch")


@pytest.mark.parametrize(
    "cls,name",
    [
        ("BesselTable", "has"),
        ("BesselTable", "diffs"),
        ("BesselTable", "__init__"),
        ("BesselTable", "_create_table"),
        ("DiffCache", "get_diff"),
        ("DiffCache", "__init__"),
    ],
)
def test_signatures(cls, name):
    actual = getattr(getattr(module("sympy_bela"), cls), name)
    assert str(inspect.signature(actual)) == str(
        inspect.signature(getattr(getattr(module("sympy"), cls), name))
    )


@pytest.mark.parametrize(
    "function",
    [
        "besselj",
        "bessely",
        "hankel1",
        "hankel2",
        "besseli",
        "besselk",
        "jn",
        "yn",
        "sin",
    ],
)
@pytest.mark.parametrize("n,z", [("3", "x"), ("a", "b"), ("z", "x")])
def test_bessel_table_diffs(function, n, z):
    def run(lib):
        root = import_compat(lib)
        table = module(lib).BesselTable()
        f = getattr(root, function)
        result = table.diffs(f, root.sympify(n), root.sympify(z))
        return (
            table.has(f),
            None if result is None else tuple(root.srepr(x) for x in result),
            len(table.table),
        )

    assert run("sympy_bela") == run("sympy")


def test_bessel_table_fresh_dummies_and_mutable_table():
    def run(lib):
        root = import_compat(lib)
        cls = module(lib).BesselTable
        table, second = cls(), cls()
        assert table.n != second.n and table.z != second.z
        table.table.clear()
        assert not table.has(root.besselj)
        table.table["custom"] = (table.n + table.z, table.n * table.z)
        result = table.diffs("custom", root.Symbol("z"), root.Symbol("x"))
        assert tuple(map(str, result)) == ("x + z", "x*z")
        return len(second.table), table.diffs("missing", object(), object())

    assert run("sympy_bela") == run("sympy")


BESSELS = ["besselj", "bessely", "hankel1", "hankel2", "besseli", "besselk", "jn", "yn"]
EXPRESSIONS = (
    ["x", "3", "sin(x)", "exp(x)", "(x**2-1)/(x-1)"]
    + [f"{f}(n,x**2)" for f in BESSELS]
    + ["besselj(x,x)", "besselj(0,x)", "besseli(0,sin(x))", "besselj(n,2)"]
)


@pytest.mark.parametrize("expression", EXPRESSIONS)
def test_diff_cache_lookup(expression):
    def run(lib):
        root = import_compat(lib)
        x = root.Symbol("x")
        cache = module(lib).DiffCache(x)
        f = root.sympify(expression)
        result = cache.get_diff(f)
        assert cache.get_diff(f) == result
        return root.srepr(result), sorted(
            (root.srepr(k), root.srepr(v)) for k, v in cache.cache.items()
        )

    assert run("sympy_bela") == run("sympy")


def test_heurisch_unhashable_keys_follow_dict_membership():
    from operator import contains

    from sympy_bela.sympy import Symbol
    from sympy_bela.sympy.integrals.heurisch import BesselTable, DiffCache

    for receiver, method in (
        (BesselTable(), "has"),
        (DiffCache(Symbol("x")), "get_diff"),
    ):
        for key in ([], {}, ([],)):
            with pytest.raises(TypeError) as expected:
                contains({}, key)
            with pytest.raises(TypeError) as direct:
                getattr(receiver, method)(key)
            assert str(direct.value) == str(expected.value)
