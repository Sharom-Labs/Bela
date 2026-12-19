"""Public coset-table wrappers retain one shared native state."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def table(lib, complete=True):
    fg = importlib.import_module(f"{lib.__name__}.combinatorics.free_groups")
    fp = importlib.import_module(f"{lib.__name__}.combinatorics.fp_groups")
    ct = importlib.import_module(f"{lib.__name__}.combinatorics.coset_table")
    group, x = fg.free_group("x")
    value = ct.CosetTable(fp.FpGroup(group, [x**2]), [])
    if complete:
        value.table = [[1, 1], [0, 0]]
        value.p = [0, 1]
    return value


def test_identity_weak_lifetime_and_copy():
    value = table(sympy_bela)
    copied = value.copy()
    value.coincidence_c(0, 1)
    value.compress()
    assert copied.table == [[1, 1], [0, 0]]


@pytest.mark.parametrize(
    "method,args",
    [
        ("is_complete", ()),
        ("compress", ()),
        ("standardize", ()),
        ("look_ahead", ()),
        ("rep", (1,)),
        ("switch", (0, 1)),
        ("coincidence_c", (0, 1)),
    ],
)
def test_native_methods_mutate_the_public_wrapper(method, args):
    value = table(sympy_bela)
    expected = table(sympy)
    result = getattr(expected, method)(*args)
    got = getattr(value, method)(*args)
    assert got == result
    assert value.table == expected.table and value.p == expected.p


@pytest.mark.parametrize("method", ["compress", "standardize"])
def test_failure_keeps_the_same_partial_state_as_sympy(method):
    def outcome(lib):
        value = table(lib, False)
        try:
            getattr(value, method)()
        except TypeError as exc:
            return str(exc), value.table, value.p
        raise AssertionError("expected incomplete-table failure")

    assert outcome(sympy_bela) == outcome(sympy)
