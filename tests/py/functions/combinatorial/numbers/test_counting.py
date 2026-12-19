"""Counting functions nC, nP, nT and nD against SymPy: values, result types,
input preservation and input protocols."""

import copy
import importlib

import pytest
from compat_imports import import_compat

REFERENCE = importlib.import_module("sympy.functions.combinatorial.numbers")
ACTUAL = importlib.import_module("sympy_bela.sympy.functions.combinatorial.numbers")


@pytest.mark.parametrize("name", ["nC", "nP", "nT"])
@pytest.mark.parametrize("n", [0, 3, "", "aab", "abc", [1, 1, 2], {"a": 2, "b": 1}])
@pytest.mark.parametrize("k", [None, 0, 1, 2, 4])
def test_reference_value_type_and_input_preservation(name, n, k):
    before = copy.deepcopy(n)
    if name == "nC" and n == "" and k in (2, 4):
        with pytest.raises(IndexError, match="pop from empty list"):
            REFERENCE.nC(n, k)
        assert ACTUAL.nC(n, k) == 0
        return
    expected = getattr(REFERENCE, name)(n, k)
    actual = getattr(ACTUAL, name)(n, k)
    assert str(actual) == str(expected)
    assert isinstance(actual, int) == isinstance(expected, int)
    assert n == before


@pytest.mark.parametrize("name", ["nC", "nP", "nT"])
def test_consumed_iterable_protocol(name):
    def items():
        yield from [1, 1, 2]

    expected = getattr(REFERENCE, name)(items())
    actual = getattr(ACTUAL, name)(items())
    assert str(actual) == str(expected)


def test_multiset_large_counts_without_materializing_items():
    n = {"a": 2**80, "b": 2**90}
    assert ACTUAL.nC(n) == REFERENCE.nC(n)


def _derangements(library, case):
    lib = import_compat(library)
    function = importlib.import_module(library + ".functions.combinatorial.numbers").nD

    class Subdict(dict):
        pass

    jobs = {
        "dict_subclass": lambda: function(Subdict(a=2, b=2)),
        "mapping_subclass": lambda: function(m=Subdict({2: 3})),
        "generator": lambda: function(iter([1, 2, 2, 3, 3, 3])),
        "symbolic_integer": lambda: function(n=lib.Integer(3)),
        "boolean": lambda: function(n=True),
        "unicode": lambda: function("😀😀ααββ"),
        "unhashable": lambda: function([[1], [2]]),
    }
    try:
        answer = jobs[case]()
        return type(answer).__name__, repr(answer)
    except (TypeError, ValueError) as error:
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "case",
    [
        "dict_subclass",
        "mapping_subclass",
        "generator",
        "symbolic_integer",
        "boolean",
        "unicode",
        "unhashable",
    ],
)
def test_live_derangements(case):
    assert _derangements("sympy_bela", case) == _derangements("sympy", case)
