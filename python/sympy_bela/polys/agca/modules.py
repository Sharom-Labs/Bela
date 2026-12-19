"""SymPy's ``sympy.polys.agca.modules``: free modules, submodules and
quotient modules over the old polynomial rings and their quotients; Rust
(``sympy_bela._sympy_bela.polys.agca``)."""

from sympy_bela._sympy_bela.polys.agca import (
    FreeModule,
    FreeModulePolyRing,
    FreeModuleQuotientRing,
    Module,
    QuotientModule,
    SubModule,
    SubModulePolyRing,
    SubModuleQuotientRing,
    SubQuotientModule,
)

__all__ = [
    "FreeModule",
    "FreeModuleElement",
    "FreeModulePolyRing",
    "FreeModuleQuotientRing",
    "Module",
    "ModuleElement",
    "ModuleOrder",
    "QuotientModule",
    "QuotientModuleElement",
    "SubModule",
    "SubModulePolyRing",
    "SubModuleQuotientRing",
    "SubQuotientModule",
]

from sympy_bela import _sympy_bela as _r
from sympy_bela.polys.polyclasses import DMP  # noqa: F401 - live source binding
from sympy_bela.polys.polyerrors import CoercionFailed  # noqa: F401 - source exception


class ModuleElement:
    """Module wrapper with ordinary module and data fields."""

    __hash__ = None


class FreeModuleElement(ModuleElement):
    """Element of a free module; data is retained without coercion."""


class QuotientModuleElement(ModuleElement):
    """Element of a quotient module."""


_r._native_install(ModuleElement, "ModuleElement")
_r._native_install(FreeModuleElement, "FreeModuleElement")
_r._native_install(QuotientModuleElement, "QuotientModuleElement")

from sympy_bela.polys.orderings import ProductOrder


class ModuleOrder(ProductOrder):
    """A product monomial order with a zeroth term as module index."""


_r._native_install(ModuleOrder, "ModuleOrder")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

_subs0, _subs1 = _r._native_function(
    "_module_order_selectors", _sys.modules[__name__]
)()

_r._native_install(FreeModuleQuotientRing, "FreeModuleQuotientRing")
