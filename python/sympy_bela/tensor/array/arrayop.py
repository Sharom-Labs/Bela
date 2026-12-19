"""Native explicit tensor algorithms."""

import sys
from collections.abc import Iterable

from sympy_bela import _sympy_bela as _r
from sympy_bela._print_helpers import Printable


class Flatten(Printable):
    """A lazy iterator over the entries of an array or matrix, in
    row-major order (a list is taken as an ``NDimArray``)."""

    def __init__(self, iterable):
        from sympy_bela.matrices.matrixbase import MatrixBase
        from sympy_bela.tensor.array import NDimArray

        if not isinstance(iterable, (Iterable, MatrixBase)):
            raise NotImplementedError("Data type not yet supported")
        if isinstance(iterable, list):
            iterable = NDimArray(iterable)
        self._iter = iterable
        self._idx = 0
        self._flat = None

    def __iter__(self):
        return self

    def __next__(self):
        if self._flat is None:
            self._flat = _r._native_function("_slim_te1_array_flatten")(self._iter)
        result = next(self._flat)
        self._idx += 1
        return result

    def next(self):
        return self.__next__()

    def _sympystr(self, printer):
        return type(self).__name__ + "(" + printer._print(self._iter) + ")"


derive_by_array = _r._native_function("derive_by_array", sys.modules[__name__])
permutedims = _r._native_function("permutedims", sys.modules[__name__])
tensorcontraction = _r._native_function("tensorcontraction", sys.modules[__name__])
tensordiagonal = _r._native_function("tensordiagonal", sys.modules[__name__])


tensorproduct = _r._native_function("tensorproduct", sys.modules[__name__])
