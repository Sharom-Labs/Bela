"""SymPy's ``sympy.series.order``: ``Order`` (``O``), the order of a
function near a point. Construction, the containment test and the
arithmetic are Rust (``sympy_bela._sympy_bela.series``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.series as _s
from sympy_bela.core.expr import Expr

__all__ = ["O", "Order"]


class Order(Expr):
    """The order of a function near a point, SymPy's ``O``:
    ``O(x + x**2)`` is ``O(x)``, ``O(x**2, (x, oo))`` is at infinity."""

    __slots__ = ()
    is_Order = True
    __new__ = _s.order_new

    @property
    def expr(self):
        return self.args[0]

    @property
    def variables(self):
        return tuple(t.args[0] for t in self.args[1:])

    @property
    def point(self):
        return tuple(t.args[1] for t in self.args[1:])

    def __contains__(self, other):
        return _s.order_in(self, other)

    def __neg__(self):
        return self


O = Order


_r._register_more({"Order": Order})
_r._native_install(Order, "Order")

_r._native_install(Order, "Order")
