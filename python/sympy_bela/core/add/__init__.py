"""SymPy's ``sympy.core.add``: ``Add``.

The constructor and methods are Rust (``sympy_bela._sympy_bela.core.add``), bound
here to SymPy's class.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.add as _a
import sympy_bela._sympy_bela.core.evalf as _ev
import sympy_bela._sympy_bela.core.mul as _m
from sympy_bela.core.basic import _args_sortkey
from sympy_bela.core.expr import Expr
from sympy_bela.core.operations import AssocOp, AssocOpDispatcher
from sympy_bela.core.sympify import sympify


def _addsort(args):
    """Sort the list ``args`` in place by ``Basic.compare``, as SymPy's."""
    args.sort(key=_args_sortkey)


class Add(Expr, AssocOp):
    __slots__ = ()
    is_Add = True

    __new__ = _a.add_new

    def _new_rawargs(self, *args, reeval=True, **kwargs):
        return _a.new_rawargs(self, *args, reeval=reeval, **kwargs)

    _from_args = classmethod(_a.from_args)
    kind = property(_a.add_kind)
    _mpc_ = property(_ev._add_mpc)

    def _eval_is_commutative(self):
        return _m.args_commutative(self)

    def _eval_derivative(self, s):
        return self.func(*[a.diff(s) for a in self.args])

    @staticmethod
    def _combine_inverse(lhs, rhs):
        """``lhs - rhs``, treating ``oo`` like a symbol so that ``oo - oo``
        is 0."""
        return _r._combine_inverse(sympify(lhs), sympify(rhs), True)


_r._native_install(Add, "Add")

# SymPy's ``add``: the sum by the class the arguments' handlers select.
add = AssocOpDispatcher("add")

# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.mul")
