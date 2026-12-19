"""Sparse explicit arrays over native nonzero storage."""

from functools import cached_property

from sympy_bela import _sympy_bela as _r
from sympy_bela.containers import Dict
from sympy_bela.core import Basic, Tuple

from .immutable_ndim_array import ImmutableNDimArray
from .mutable_ndim_array import MutableNDimArray
from .ndim_array import NDimArray


class SparseNDimArray(NDimArray):
    def __new__(cls, *args, **kwargs):
        return ImmutableSparseNDimArray(*args, **kwargs)

    @property
    def _sparse_array(self):
        return Dict(self._array_storage.data())


class ImmutableSparseNDimArray(SparseNDimArray, ImmutableNDimArray):
    def __new__(cls, iterable=None, shape=None, **kwargs):
        storage = _r._array_storage(iterable, shape, True, True)
        return Basic.__new__(cls, Dict(storage.data()), Tuple(*storage.shape))

    @cached_property
    def _array_storage(self):
        # Immutable: build the native storage once per instance.
        return _r._array_storage(self.args[0], self.args[1], True)

    __hash__ = Basic.__hash__


class MutableSparseNDimArray(MutableNDimArray, SparseNDimArray):
    @property
    def _sparse_array(self):
        return self._array_storage.data()

    def __new__(cls, iterable=None, shape=None, **kwargs):
        return object.__new__(cls)

    def __init__(self, iterable=None, shape=None, **kwargs):
        self._array_storage = _r._array_storage(iterable, shape, True)


__all__ = ["ImmutableSparseNDimArray", "MutableSparseNDimArray", "SparseNDimArray"]

_r._native_install(SparseNDimArray, "SparseNDimArray")
_r._native_install(MutableSparseNDimArray, "MutableSparseNDimArray")
_r._native_install(ImmutableSparseNDimArray, "ImmutableSparseNDimArray")
