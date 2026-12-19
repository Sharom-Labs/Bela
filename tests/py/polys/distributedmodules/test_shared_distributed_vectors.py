"""Distributed vectors share the polynomial conversion kernels in both adapters."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_distributed_vector_options_and_iterator(library):
    lib = import_compat(library)
    dm = importlib.import_module(library + ".polys.distributedmodules")
    x, y = lib.symbols("x y")
    f = dm.sdm_from_vector([x + y, 0, x**2], lib.lex, lib.QQ, gens=(y, x))
    assert dm.sdm_to_vector(iter(f), (y, x), lib.QQ, n=3) == [x + y, 0, x**2]


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_distributed_duplicate_terms_last_wins(library):
    lib = import_compat(library)
    dm = importlib.import_module(library + ".polys.distributedmodules")
    x = lib.Symbol("x")
    f = [((0, 1), lib.QQ(2)), ((0, 1), lib.QQ(3)), ((-1, 1), lib.QQ(7))]
    assert dm.sdm_to_vector(f, [x], lib.QQ) == [3 * x, 0]
    assert dm.sdm_to_vector(f, [x], lib.QQ, n=-1) == []


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_distributed_rank_uses_index_protocol(library):
    lib = import_compat(library)
    dm = importlib.import_module(library + ".polys.distributedmodules")
    x = lib.Symbol("x")
    with pytest.raises(TypeError):
        dm.sdm_to_vector([], [x], lib.QQ, n=1.5)

    class Rank:
        def __index__(self):
            return 2

    assert dm.sdm_to_vector([], [x], lib.QQ, n=Rank()) == [0, 0]
