"""Object-M, G25: source-compatible sorting under a partial order.

Tensor indices whose types share a name but differ in dimension are
incomparable, so only CPython's own algorithm gives SymPy's order, which
must agree with live SymPy.
"""

import importlib
import itertools

import pytest


def lib(name):
    return importlib.import_module(f"{name}.tensor.tensor")


def indices(t):
    T3 = t.TensorIndexType("T", dim=3)
    T4 = t.TensorIndexType("T", dim=4)
    return [
        t.TensorIndex("z", T3),
        t.TensorIndex("y", T3),
        t.TensorIndex("a", T4),
        t.TensorIndex("a", T3),
        t.TensorIndex("b", T4),
    ]


def names(xs):
    return [(str(i), str(i.tensor_index_type.dim)) for i in xs]


@pytest.mark.parametrize("perm", list(itertools.permutations(range(5)))[::7])
def test_free_indices_sort_like_sympy(perm):
    sym, ours = indices(lib("sympy")), indices(lib("sympy_bela"))
    sym_in = [sym[i] for i in perm]
    our_in = [ours[i] for i in perm]
    expected = lib("sympy")._IndexStructure._free_dum_from_indices(*sym_in)[0]
    got = lib("sympy_bela")._IndexStructure._free_dum_from_indices(*our_in)[0]
    assert [(names([i])[0], p) for i, p in got] == [
        (names([i])[0], p) for i, p in expected
    ]


def test_sorted_of_indices_matches_sympy():
    sym, ours = indices(lib("sympy")), indices(lib("sympy_bela"))
    assert names(sorted(ours)) == names(sorted(sym))
    assert names(sorted(ours, reverse=True)) == names(sorted(sym, reverse=True))


@pytest.mark.parametrize(("i", "j"), list(itertools.product(range(5), repeat=2)))
def test_index_lt_is_the_source_tuple_comparison(i, j):
    sym, ours = indices(lib("sympy")), indices(lib("sympy_bela"))
    expected = sym[i] < sym[j]
    assert (ours[i] < ours[j]) is expected


def test_head_and_type_lt():
    for name in ("sympy", "sympy_bela.sympy"):
        t = lib(name)
        L = t.TensorIndexType("L")
        M = t.TensorIndexType("M")
        A = t.TensorHead("A", [L])
        B = t.TensorHead("A", [M])
        assert (L < M, M < L, A < B, B < A) == (True, False, True, False)


@pytest.mark.parametrize("name", ["sympy", "sympy_bela.sympy"])
def test_legacy_inconsistent_assumptions_keep_three_arguments(name):
    # Lane D (G6): the engine's legacy deduction path raises SymPy's
    # `InconsistentAssumptions(kb, fact, value)`, so the source `__str__`
    # (`kb, fact, value = self.args`) can unpack it.
    mod = importlib.import_module(name)
    facts = importlib.import_module(f"{name}.core.facts")
    with pytest.raises(facts.InconsistentAssumptions) as info:
        mod.Symbol("x", positive=True, negative=True)
    kb, fact, value = info.value.args
    assert isinstance(kb, facts.FactKB)
    assert (fact, value) == ("negative", True)
    sym_info = None
    try:
        importlib.import_module("sympy").Symbol("x", positive=True, negative=True)
    except Exception as e:  # noqa: BLE001
        sym_info = e
    assert str(info.value) == str(sym_info)
    assert dict(kb) == dict(sym_info.args[0])
