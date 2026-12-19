"""Immutable explicit array family."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.core import Basic

from .ndim_array import NDimArray


class ImmutableNDimArray(NDimArray, Basic):
    __hash__ = Basic.__hash__


_r._native_install(ImmutableNDimArray, "ImmutableNDimArray")
