"""Mutable N-dimensional arrays: aliasing, copies and pickling, slice
assignment, sparse storage order, conversion identity and subclass results."""

import copy
import importlib
import pickle

import pytest
from sympy_bela.sympy import (
    Array,
    Integer,
    MutableDenseNDimArray,
    MutableSparseNDimArray,
)


def test_live_dense_alias_and_independent_copy():
    a = MutableDenseNDimArray([[1, 2], [3, 4]])
    alias = a
    independent = copy.deepcopy(a)
    a[:, 1] = [8, 9]
    assert alias.tolist() == [[1, 8], [3, 9]]
    assert independent.tolist() == [[1, 2], [3, 4]]
    assert pickle.loads(pickle.dumps(a)) == a
    assert a[::-1, :] == MutableDenseNDimArray([[3, 9], [1, 8]])


def test_sparse_delete_reinsert_preserves_dictionary_order():
    a = MutableSparseNDimArray({2: 5, 0: 3}, (3,))
    a[2] = 0
    a[2] = 7
    assert list(a) == [3, 0, 7]
    assert (-a).tolist() == [-3, 0, -7]


def test_selection_validates_before_committing():
    a = MutableDenseNDimArray([[1, 2], [3, 4]])
    with pytest.raises(ValueError, match="array shape mismatch"):
        a[:, 0] = [[7], [8]]
    assert a.tolist() == [[1, 2], [3, 4]]
    with pytest.raises(ValueError, match="could not determine shape unambiguously"):
        Array([[1], [2, 3]])
    with pytest.raises(ValueError, match="negative shape"):
        Array([1], (-1,))


def test_reentrant_scalar_coercion_does_not_hold_a_storage_borrow():
    a = MutableDenseNDimArray([1, 2])

    class Cell:
        def _sympy_(self):
            a[1] = 11
            return Integer(7)

    a[0] = Cell()
    assert a.tolist() == [7, 11]


def test_protocol_subclass_result_uses_actual_constructor():
    class Dense(MutableDenseNDimArray):
        pass

    a = Dense([1, 2, 3])
    b = a[1:]
    assert type(b) is Dense
    assert b.tolist() == [2, 3]


@pytest.mark.parametrize("sparse", [False, True])
@pytest.mark.parametrize("mutable", [False, True])
def test_array_conversion_identity(sparse, mutable):
    for library in ("sympy", "sympy_bela"):
        arrays = importlib.import_module(library + ".tensor.array")
        kind = (
            ("Mutable" if mutable else "Immutable")
            + ("Sparse" if sparse else "Dense")
            + "NDimArray"
        )
        cls = getattr(arrays, kind)
        value = cls([1, 2], (2,))
        convert = "as_mutable" if mutable else "as_immutable"
        assert getattr(value, convert)() is value
        for cloned in (
            copy.copy(value),
            copy.deepcopy(value),
            pickle.loads(pickle.dumps(value)),
        ):
            assert type(cloned) is cls
            assert getattr(cloned, convert)() is cloned
        if mutable:
            alias = value.as_mutable()
            alias[0] = 9
            assert value[0] == 9
