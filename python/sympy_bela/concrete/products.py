"""SymPy's ``sympy.concrete.products``: ``Product`` and ``product``.
Evaluation and the methods are Rust (``sympy_bela._sympy_bela.concrete``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.concrete as _c
from sympy_bela.concrete.expr_with_intlimits import ExprWithIntLimits

__all__ = ["Product", "product"]


class Product(ExprWithIntLimits):
    """An unevaluated product: ``Product(f, (i, a, b))`` is ``f``
    multiplied over the integers ``i`` from ``a`` to ``b``."""

    __slots__ = ()

    @property
    def term(self):
        return self.args[0]

    def _eval_rewrite_as_Sum(self, *args, **kwargs):
        return _c.product_as_sum(self)


product = _r._native_function("product", sys.modules[__name__])


_r._register_more({"Product": Product})
_r._native_install(Product, "Product")
