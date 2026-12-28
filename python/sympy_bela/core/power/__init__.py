"""SymPy's ``sympy.core.power``: ``Pow``.

The constructor and methods are Rust (``sympy_bela._sympy_bela.core.power``), bound
here to SymPy's class.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.power as _p
from sympy_bela.core.expr import Expr
from sympy_bela.multipledispatch import Dispatcher


class Pow(Expr):
    __slots__ = ()
    is_Pow = True

    __new__ = _p.pow_new
    base = property(_p.base)
    exp = property(_p.exp)
    kind = property(_p.pow_kind)

    def _eval_derivative(self, s):
        from sympy_bela.functions.elementary.exponential import log

        base, exp = self.base, self.exp
        return self * (exp.diff(s) * log(base) + base.diff(s) * exp / base)


# is_constant: a shared native operation.
_r._native_install(Pow, "Pow")

# SymPy's ``power`` dispatcher: ``Pow`` unless registered otherwise.
power = Dispatcher("power")
power.add((object, object), Pow)

# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.function")
