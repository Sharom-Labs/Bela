"""Monomial orders with general instance state and shared Rust operations."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime
from sympy_bela.core.symbol import Symbol  # noqa: F401 - live source binding
from sympy_bela.utilities.iterables import iterable  # noqa: F401 - live source binding


class MonomialOrder:
    alias = None
    is_global = None
    is_default = False


class LexOrder(MonomialOrder):
    alias = "lex"
    is_global = True
    is_default = True


class GradedLexOrder(MonomialOrder):
    alias = "grlex"
    is_global = True


class ReversedGradedLexOrder(MonomialOrder):
    alias = "grevlex"
    is_global = True


class ProductOrder(MonomialOrder):
    @property
    def is_global(self):
        return _runtime.obj_property(
            self, "sympy.polys.orderings.ProductOrder", "is_global"
        )


class InverseOrder(MonomialOrder):
    @property
    def is_global(self):
        return _runtime.obj_property(
            self, "sympy.polys.orderings.InverseOrder", "is_global"
        )


class _ItemGetter:
    __hash__ = None


for _class in (
    MonomialOrder,
    LexOrder,
    GradedLexOrder,
    ReversedGradedLexOrder,
    ProductOrder,
    InverseOrder,
    _ItemGetter,
):
    _r._native_install(_class, _class.__name__)

lex, grlex, grevlex, ilex, igrlex, igrevlex = _r._native_function(
    "_slim_po3_order_defaults"
)()
_monomial_key = {
    "lex": lex,
    "grlex": grlex,
    "grevlex": grevlex,
    "ilex": ilex,
    "igrlex": igrlex,
    "igrevlex": igrevlex,
}

monomial_key = _r._native_function("monomial_key", _sys.modules[__name__])
build_product_order = _r._native_function("build_product_order", _sys.modules[__name__])

__all__ = ["grevlex", "grlex", "igrevlex", "igrlex", "ilex", "lex"]
