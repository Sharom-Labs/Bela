"""Dense explicit arrays over native storage."""

from functools import cached_property

from sympy_bela import _sympy_bela as _r
from sympy_bela.core import Basic, Tuple

from .immutable_ndim_array import ImmutableNDimArray
from .mutable_ndim_array import MutableNDimArray
from .ndim_array import ArrayKind, NDimArray


class DenseNDimArray(NDimArray):
    def __new__(cls, *args, **kwargs):
        return ImmutableDenseNDimArray(*args, **kwargs)

    @cached_property
    def _array(self):
        return self._flat

    @property
    def kind(self):
        return ArrayKind._union(self._flat)


class ImmutableDenseNDimArray(DenseNDimArray, ImmutableNDimArray):
    def __new__(cls, iterable, shape=None, **kwargs):
        storage = _r._array_storage(iterable, shape, False, True)
        obj = Basic.__new__(cls, Tuple(*storage.data()), Tuple(*storage.shape))
        obj.__dict__.setdefault("_array_storage", storage)
        return obj

    @cached_property
    def _array_storage(self):
        # Immutable: build the native storage once per instance.
        return _r._array_storage(self.args[0], self.args[1], False)

    __hash__ = Basic.__hash__


class MutableDenseNDimArray(DenseNDimArray, MutableNDimArray):
    def __new__(cls, iterable=None, shape=None, **kwargs):
        return object.__new__(cls)

    def __init__(self, iterable=None, shape=None, **kwargs):
        self._array_storage = _r._array_storage(iterable, shape, False)


Array = ImmutableDenseNDimArray
__all__ = [
    "DenseNDimArray",
    "ImmutableDenseNDimArray",
    "MutableDenseNDimArray",
    "NDimArray",
]

_r._native_install(DenseNDimArray, "DenseNDimArray")
_r._native_install(MutableDenseNDimArray, "MutableDenseNDimArray")
_r._native_install(ImmutableDenseNDimArray, "ImmutableDenseNDimArray")
