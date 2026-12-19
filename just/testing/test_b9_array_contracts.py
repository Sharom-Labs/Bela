"""Live SymPy field/alias contracts for the pending array/Flatten family.

These specify source behaviour, not successful bela parity or coverage.
Run through CPU slots with the project's Python interpreter.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import copy
import gc
import pickle
import types
import weakref

import pytest
from sympy import (
    Dict,
    ImmutableDenseNDimArray,
    ImmutableSparseNDimArray,
    Integer,
    MutableDenseNDimArray,
    MutableSparseNDimArray,
)
from sympy.tensor.array.arrayop import Flatten


@pytest.mark.parametrize("cls", [MutableDenseNDimArray, ImmutableDenseNDimArray])
def test_flatten_reads_the_authoritative_dense_list_on_each_next(cls):
    array = cls([1, 2, 3])
    cells = array._array
    assert type(cells) is list
    iterator = Flatten(array)
    assert vars(iterator) == {"_iter": array, "_idx": 0}
    assert next(iterator) == 1
    marker = object()
    cells[1] = marker
    assert array[1] is marker
    assert next(iterator) is marker
    # Shallow copying the iterator shares the array, not an independent cursor
    # over a mathematical snapshot. The index itself is copied by value.
    clone = copy.copy(iterator)
    assert clone._iter is array and clone._idx == iterator._idx == 2
    cells[2] = marker
    assert next(clone) is marker and next(iterator) is marker
    with pytest.raises(StopIteration):
        next(iterator)
    assert iterator._idx == 3


@pytest.mark.parametrize("cls", [MutableSparseNDimArray, ImmutableSparseNDimArray])
def test_flatten_reads_the_authoritative_sparse_dict_on_each_next(cls):
    array = cls({1: 2}, (3,))
    cells = array._sparse_array
    iterator = Flatten(array)
    # Missing entries are primitive Python zeros, not symbolic S.Zero.
    assert type(next(iterator)) is int
    marker = object()
    if cls is ImmutableSparseNDimArray:
        assert type(cells) is Dict
        with pytest.raises(NotImplementedError, match="SymPy Dicts are Immutable"):
            cells[1] = marker
        # Basic-backed does not make its instance dictionary immutable.
        cells = {1: marker}
        array._sparse_array = cells
    else:
        assert type(cells) is dict
        cells[1] = marker
    assert array[1] is marker and next(iterator) is marker
    cells[2] = marker
    assert next(iterator) is marker
    assert iterator._idx == 3


def test_flatten_reloads_replaced_storage_and_index():
    array = MutableDenseNDimArray([1, 2, 3])
    iterator = Flatten(array)
    assert next(iterator) == 1
    replacement = [4, 5, 6]
    array._array = replacement
    assert next(iterator) == 5
    iterator._idx = 0
    assert next(iterator) == 4
    assert array._array is replacement


@pytest.mark.parametrize(
    "cls,field",
    [(MutableDenseNDimArray, "_array"), (MutableSparseNDimArray, "_sparse_array")],
)
def test_mutable_array_transfer_preserves_field_aliases_and_cycles(cls, field):
    array = cls([1, 2, 3])
    cells = getattr(array, field)
    array.alias = cells
    array.owner = array
    shallow = copy.copy(array)
    assert shallow is not array
    assert shallow.alias is getattr(shallow, field) is cells
    assert shallow.owner is array
    protocols = range(6)
    if cls is MutableSparseNDimArray:
        # Sparse construction sympifies nonzero cells; their Basic pickle
        # contract rejects protocols 0/1, unlike the raw dense integer cells.
        for protocol in (0, 1):
            with pytest.raises(NotImplementedError, match="Only pickle protocol 2"):
                pickle.dumps(array, protocol)
        protocols = range(2, 6)
    for clone in [copy.deepcopy(array)] + [
        pickle.loads(pickle.dumps(array, protocol)) for protocol in protocols
    ]:
        assert clone is not array and clone == array
        assert clone.owner is clone
        assert clone.alias is getattr(clone, field)
        assert clone.alias is not cells


def test_mutable_dense_and_sparse_constructors_have_distinct_cell_types():
    dense = MutableDenseNDimArray([1, 2])
    sparse = MutableSparseNDimArray([1, 2])
    assert type(dense._array[0]) is int
    assert isinstance(sparse._sparse_array[0], Integer)
    assert type(dense[0]) is int
    assert isinstance(sparse[0], Integer)


def test_flatten_list_conversion_owns_real_source_fields():
    values = [1, 2]
    iterator = Flatten(values)
    assert type(iterator._iter) is ImmutableDenseNDimArray
    assert set(vars(iterator._iter)) == {"_shape", "_array", "_rank", "_loop_size"}
    assert iterator._iter._array is not values
    values[0] = 99
    assert next(iterator) == 1
    iterator._iter._array[1] = 42
    assert next(iterator) == 42


@pytest.mark.parametrize("started", [False, True])
@pytest.mark.parametrize(
    "cls",
    [
        MutableDenseNDimArray,
        ImmutableDenseNDimArray,
        MutableSparseNDimArray,
        ImmutableSparseNDimArray,
    ],
)
def test_array_iteration_is_a_real_lazy_generator_with_owner_lifecycle(cls, started):
    array = cls([1, 2, 3])
    owner = weakref.ref(array)
    iterator = iter(array)
    assert type(iterator) is types.GeneratorType
    assert iterator.__qualname__ == "NDimArray.__iter__.<locals>.iterator"
    assert iterator.gi_frame.f_locals["self"] is array
    if started:
        assert next(iterator) == 1
    else:
        with pytest.raises(TypeError, match="just-started generator"):
            iterator.send(1)
    for transfer in (copy.copy, copy.deepcopy):
        with pytest.raises(TypeError, match="generator"):
            transfer(iterator)
    for protocol in range(6):
        with pytest.raises(TypeError, match="generator"):
            pickle.dumps(iterator, protocol)
    del array
    gc.collect()
    assert owner() is not None
    iterator.close()
    gc.collect()
    assert iterator.gi_frame is None
    # CPython retains an unstarted generator's closure until its own release;
    # closing a suspended generator clears the capture immediately.
    assert (owner() is None) is started
    del iterator
    gc.collect()
    assert owner() is None
