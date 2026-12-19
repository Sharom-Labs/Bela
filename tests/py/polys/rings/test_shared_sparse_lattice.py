"""Sparse lattice results remain sparse and own their matrix storage."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_sparse_lattice_change_of_basis_and_ownership(library):
    lib = import_compat(library)
    cls = importlib.import_module(library + ".polys.matrices.sdm").SDM
    a = cls.from_list([[1, 2, 3], [3, 5, 7]], (2, 3), lib.ZZ)
    original = a.copy()
    basis, change = a.lll_transform(delta=lib.QQ(1, 2))
    assert isinstance(basis, cls)
    assert isinstance(change, cls)
    assert change.matmul(a) == basis
    assert a == original
    assert a.lll(delta=lib.QQ(1, 2)) == basis
    a[0][0] = 100
    assert change.matmul(original) == basis
    assert basis != a.lll(delta=lib.QQ(1, 2))
