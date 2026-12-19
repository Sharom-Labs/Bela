"""The sequence helpers and graph functions of
``sympy_bela.utilities.iterables`` against SymPy's: same values, types and
exceptions."""

import operator

import pytest
from utilities_compare import check

V = [2, 3, 5, 7, 8, 9, 10, 11]
E = [(7, 11), (7, 8), (5, 11), (3, 8), (3, 10), (11, 2), (11, 9), (11, 10), (8, 9)]

CASES = [
    ("is_palindromic", ("abba",), {}),
    ("is_palindromic", ("abcba", 1), {}),
    ("is_palindromic", ([1, 2, 3, 1], 0, 3), {}),
    ("is_palindromic", ("ab", -5, 99), {}),
    ("flatten", ([1, [2, (3, {4})], [[5]]],), {}),
    ("flatten", ([1, [2, [3, [4]]]],), {"levels": 1}),
    ("flatten", ([1, [2, [3, [4]]]],), {"levels": 0}),
    ("flatten", ([1, [2]],), {"levels": -1}),
    ("flatten", ([1, (2, [3])],), {"cls": tuple}),
    ("unflatten", (list(range(6)),), {}),
    ("unflatten", (list(range(6)), 3), {}),
    ("unflatten", (list(range(5)),), {}),
    ("reshape", (list(range(8)), [2]), {}),
    ("reshape", (list(range(8)), [2, [2]]), {}),
    ("reshape", (tuple(range(12)), (2, [1, (2,)])), {}),
    ("reshape", (list(range(5)), [2]), {}),
    ("group", ([1, 1, 2, 2, 2, 3, 1],), {}),
    ("group", ([1, 1, 2, 2, 2, 3, 1],), {"multiple": False}),
    ("group", ("",), {}),
    ("multiset", ("mississippi",), {}),
    ("take", (range(10), 3), {}),
    ("take", ([1, 2], 5), {}),
    ("dict_merge", ({1: 2}, {3: 4, 1: 5}), {}),
    ("common_prefix", ([1, 2, 3], [1, 2, 3]), {}),
    ("common_prefix", ([1, 2, 3], []), {}),
    ("common_prefix", ([1, 2, 3],), {}),
    ("common_prefix", ("abc", "abd", "ab"), {}),
    ("common_suffix", ([1, 2, 3], [1, 2, 3]), {}),
    ("common_suffix", ([1, 2, 3], [4]), {}),
    ("common_suffix", ("xabc", "abc"), {}),
    ("rotate_left", ([1, 2, 3], 1), {}),
    ("rotate_left", ("abcd", -1), {}),
    ("rotate_left", ([], 3), {}),
    ("rotate_right", ([1, 2, 3], 4), {}),
    ("least_rotation", ([3, 1, 5, 1, 2],), {}),
    ("least_rotation", ("bca",), {}),
    ("least_rotation", ([3, 1, 5, 1, 2],), {"key": lambda x: -x}),
    ("minlex", ("11010011000",), {"directed": True}),
    ("minlex", ("11010011000",), {"directed": False}),
    ("runs", ([0, 1, 2, 2, 1, 4, 3, 2, 2],), {}),
    ("runs", ([0, 1, 2, 2, 1, 4, 3, 2, 2],), {"op": operator.ge}),
    ("runs", ([1, 3, 2],), {"op": operator.gt}),
    ("has_dups", ([1, 2, 1],), {}),
    ("has_dups", ({1: 2},), {}),
    ("has_dups", ([[1], [2], [1]],), {}),
    ("has_dups", ([[1], [2]],), {}),
    ("has_variety", ((1, 2, 1),), {}),
    ("has_variety", ((1, 1, 1),), {}),
    ("has_variety", ((),), {}),
    ("sift", (list(range(5)), lambda x: x % 2), {}),
    ("sift", (list(range(5)), lambda x: x % 2 == 0), {"binary": True}),
    ("sift", (list(range(5)), lambda x: x % 3), {"binary": True}),
    ("filter_symbols", ([1, 2, 3, 4], [2, 4]), {}),
    ("topological_sort", ((V, [*E, (10, 7)]),), {}),
    (
        "strongly_connected_components",
        (([1, 2, 3, 4], [(1, 2), (2, 3), (3, 2), (2, 4)]),),
        {},
    ),
    ("strongly_connected_components", (([1, 2, 3], [(1, 2), (2, 1), (3, 3)]),), {}),
    ("connected_components", (([1, 2, 3, 4], [(1, 2), (2, 3)]),), {}),
    ("connected_components", (([1, 2], [(1, 5)]),), {}),
]


@pytest.mark.parametrize(
    ("name", "args", "kwargs"), CASES, ids=[f"{c[0]}-{i}" for i, c in enumerate(CASES)]
)
def test_same_result_as_sympy(name, args, kwargs):
    check("iterables", name, *args, **kwargs)


def test_sift_is_a_defaultdict():
    from collections import defaultdict

    from sympy_bela.sympy.utilities.iterables import sift

    d = sift([1, 2, 3], lambda x: x > 1)
    assert type(d) is defaultdict and d["missing"] == []
    payload = []
    d = sift([payload, payload], lambda x: "group")
    assert d["group"][0] is payload and d["group"][1] is payload


def test_iterable_and_is_sequence():
    import sympy_bela.sympy as sympy_bela
    from sympy.utilities import iterables as sp
    from sympy_bela.sympy.utilities import iterables as rs

    for x in [[1], "ab", {1: 2}, 3, (i for i in []), sympy_bela.Tuple(1), set()]:
        y = sympy_bela.sympify(x) if isinstance(x, sympy_bela.Basic) else x
        assert rs.iterable(x) == sp.iterable(
            y if not isinstance(y, sympy_bela.Basic) else (1,)
        )
        assert rs.is_sequence(x) == sp.is_sequence(
            y if not isinstance(y, sympy_bela.Basic) else (1,)
        )
    assert rs.is_sequence({1}, set) and sp.is_sequence({1}, set)


def test_capture():
    import sys

    from sympy_bela.sympy.utilities.iterables import capture

    previous = sys.stdout
    assert capture(lambda: print("hi")) == "hi\n"
    assert sys.stdout is previous
    error = RuntimeError("after print")

    def fail():
        print("partial")
        raise error

    with pytest.raises(RuntimeError) as caught:
        capture(fail)
    assert caught.value is error
    assert sys.stdout is previous


def test_deprecated_aliases_warn():
    import sympy_bela.sympy as sympy_bela
    from sympy_bela.sympy.utilities.exceptions import SymPyDeprecationWarning
    from sympy_bela.sympy.utilities.iterables import (
        default_sort_key,
        ordered,
        postorder_traversal,
    )

    x, y = sympy_bela.symbols("x y")
    with pytest.warns(SymPyDeprecationWarning):
        assert list(ordered([y, x])) == [x, y]
    with pytest.warns(SymPyDeprecationWarning):
        default_sort_key(x)
    with pytest.warns(SymPyDeprecationWarning):
        list(postorder_traversal(x + y))


# Table-fuzzer edge cases (docs/notes/fuzz-table-2026-11-17.md): bela gives
# SymPy's result or raises its exception.
def _exec_outcome(lib, code):
    """Run `code` (with `LIB` naming the library) and return `r`'s srepr,
    or the exception class and message."""
    ns = {"LIB": lib}
    try:
        exec(f"from {lib.__name__} import *\n" + code.replace("LIB", lib.__name__), ns)  # noqa: S102
    except Exception as e:  # noqa: BLE001 - the exception is the outcome
        return (type(e).__name__, str(e))
    r = ns["r"]
    return repr(r) if isinstance(r, (list, tuple, int)) else lib.srepr(r)


@pytest.mark.parametrize(
    "code",
    [
        # multiset_partitions with n <= 0: _set_partitions(n) indexed an
        # empty list.
        "from LIB.utilities.iterables import multiset_partitions as m; r = list(m(-1))",
        "from LIB.utilities.iterables import multiset_partitions as m; r = list(m(0))",
        "from LIB.utilities.iterables import multiset_partitions as m; r = list(m(0, 1))",
        # multiset_combinations with a negative n: `[k]*n` (empty) once per
        # group with `v >= n` (was one `[]`).
        "from LIB.utilities.iterables import multiset_combinations as m; r = list(m([1, 2], -1))",
        "from LIB.utilities.iterables import multiset_combinations as m; r = list(m([1, 1, 2], -3))",
        "from LIB.utilities.iterables import multiset_combinations as m; r = list(m({1: 2, 2: 1}, -1))",
        "from LIB.utilities.iterables import multiset_combinations as m; r = list(m('aab', -2))",
        # reshape with a negative template entry: Python's negative slice
        # bounds (was padded with empty tuples).
        "from LIB.utilities.iterables import reshape; r = reshape(list(range(8)), (-1, 2))",
        "from LIB.utilities.iterables import reshape; r = reshape(list(range(8)), (2, -1))",
        "from LIB.utilities.iterables import reshape; r = reshape(tuple(range(9)), (-2, 3, 2))",
        "from LIB.utilities.iterables import reshape; r = reshape(list(range(8)), (4, 2))",
    ],
)
def test_nonpositive_sizes_and_negative_templates(code):
    import sympy
    import sympy_bela.sympy as sympy_bela

    assert _exec_outcome(sympy_bela, code) == _exec_outcome(sympy, code)
