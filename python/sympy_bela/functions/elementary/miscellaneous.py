"""SymPy's ``sympy.functions.elementary.miscellaneous``: ``sqrt``,
``root``, ``cbrt``, ``real_root``, ``Rem`` and the lattice functions ``Min`` and
``Max``
(built-in bela functions; the constructors are
``sympy_bela._sympy_bela.functions.elementary``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.elementary as _el
from sympy_bela.core._operations import _InstanceDefault
from sympy_bela.core.expr import Expr
from sympy_bela.core.function import Application, DefinedFunction
from sympy_bela.core.operations import LatticeOp
from sympy_bela.core.singleton import S
from sympy_bela.lambda_function import Id, IdentityFunction  # noqa: F401 (SymPy's namespace)

__all__ = [
    "Id",
    "Max",
    "Min",
    "MinMaxBase",
    "Rem",
    "cbrt",
    "real_root",
    "root",
    "sqrt",
]

# Shared native operations.
sqrt = _r._native_function("sqrt", sys.modules[__name__])
cbrt = _r._native_function("cbrt", sys.modules[__name__])
root = _r._native_function("root", sys.modules[__name__])


class MinMaxBase(Expr, LatticeOp):
    """``Min`` and ``Max``: lattice operations on real arguments."""

    __slots__ = ()
    __new__ = _el.minmax_new
    _argset = _InstanceDefault(_el.argset)


_r._native_install(MinMaxBase, "MinMaxBase")


class Max(MinMaxBase, Application):
    """The maximum of real arguments, ``Max(x, y, ...)``."""

    __slots__ = ()
    zero = S.Infinity
    identity = S.NegativeInfinity


class Min(MinMaxBase, Application):
    """The minimum of real arguments, ``Min(x, y, ...)``."""

    __slots__ = ()
    zero = S.NegativeInfinity
    identity = S.Infinity


class Rem(DefinedFunction):
    """The remainder ``p - int(p/q)*q`` of ``p`` divided by ``q``, with the
    sign of ``p`` (C's ``%``)."""

    __slots__ = ()


_r._register_more({"Max": Max, "Min": Min, "Rem": Rem})

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

real_root = _f4._native_function("real_root", _f4sys.modules[__name__])
del _f4, _f4sys
