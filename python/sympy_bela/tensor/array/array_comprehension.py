"""SymPy array comprehensions over the shared native object model."""

import itertools  # noqa: F401 - live iterator primitive binding
import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime
from sympy_bela.core import Basic, Expr, Integer, Symbol, Tuple  # noqa: F401 - live kernel globals
from sympy_bela.core.sympify import _sympify, sympify  # noqa: F401 - live kernel globals
from sympy_bela.tensor.array.dense_ndim_array import ImmutableDenseNDimArray  # noqa: F401 - live kernel global

__all__ = ["ArrayComprehension", "ArrayComprehensionMap", "isLambda"]


class ArrayComprehension(Basic):
    """An array of ``function`` over the ranges of its limits."""

    @property
    def function(self):
        return _runtime.obj_property(
            self,
            "sympy.tensor.array.array_comprehension.ArrayComprehension",
            "function",
        )

    @property
    def limits(self):
        return _runtime.obj_property(
            self, "sympy.tensor.array.array_comprehension.ArrayComprehension", "limits"
        )

    @property
    def shape(self):
        return _runtime.obj_property(
            self, "sympy.tensor.array.array_comprehension.ArrayComprehension", "shape"
        )

    @property
    def variables(self):
        return _runtime.obj_property(
            self,
            "sympy.tensor.array.array_comprehension.ArrayComprehension",
            "variables",
        )

    @property
    def bound_symbols(self):
        return _runtime.obj_property(
            self,
            "sympy.tensor.array.array_comprehension.ArrayComprehension",
            "bound_symbols",
        )

    @property
    def free_symbols(self):
        return _runtime.obj_property(
            self,
            "sympy.tensor.array.array_comprehension.ArrayComprehension",
            "free_symbols",
        )

    @property
    def is_shape_numeric(self):
        return _runtime.obj_property(
            self,
            "sympy.tensor.array.array_comprehension.ArrayComprehension",
            "is_shape_numeric",
        )


isLambda = _r._native_function("isLambda", _sys.modules[__name__])


class ArrayComprehensionMap(ArrayComprehension):
    """An array of a lambda's values over the ranges of its limits."""

    def __new__(cls, function, *symbols, **assumptions):
        # The native class family is installed on first construction, where
        # the class used to register its node class: an eager install would
        # register it at import and renumber every later node class.
        _install_map()
        return ArrayComprehensionMap.__new__(cls, function, *symbols, **assumptions)

    @property
    def func(self):
        class _(ArrayComprehensionMap):
            def __new__(cls, *args, **kwargs):
                return ArrayComprehensionMap(self._lambda, *args, **kwargs)

        return _


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(ArrayComprehension, "ArrayComprehension")


_map_installed = []


def _install_map():
    if not _map_installed:
        _map_installed.append(True)
        _r._native_install(ArrayComprehensionMap, "ArrayComprehensionMap")
