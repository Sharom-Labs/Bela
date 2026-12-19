"""Mutable explicit array family (not an expression node)."""

from sympy_bela import _sympy_bela as _r

from .ndim_array import NDimArray


class MutableNDimArray(NDimArray):
    __hash__ = None

    @property
    def shape(self):
        return tuple(self._array_storage.shape)

    @property
    def free_symbols(self):
        return _r._native_function("_slim_te1_array_symbols")(self)

    def _sympystr(self, printer):
        # Rank-zero printing uses scalar indexing, including its native error
        # for valueless arrays. Freezing has a different constructor error.
        if not self.shape:
            return printer._print(self[()])
        # The engine prints the immutable form for shaped arrays.
        return printer._print(self.as_immutable())

    def __str__(self):
        from sympy_bela.printing.str import StrPrinter

        return self._sympystr(StrPrinter())

    __repr__ = __str__

    def _sympy_(self):
        return self.as_immutable()


_r._native_install(MutableNDimArray, "MutableNDimArray")
