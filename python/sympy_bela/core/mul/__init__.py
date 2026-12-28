"""SymPy's ``sympy.core.mul``: ``Mul``.

The constructor and methods are Rust (``sympy_bela._sympy_bela.core.mul``), bound
here to SymPy's class.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.evalf as _ev
import sympy_bela._sympy_bela.core.mul as _m
from sympy_bela._sympy_bela.core.mul import _keep_coeff  # noqa: F401
from sympy_bela.core.basic import _args_sortkey
from sympy_bela.core.expr import Expr
from sympy_bela.core.operations import AssocOp, AssocOpDispatcher
from sympy_bela.core.singleton import S
from sympy_bela.core.sympify import sympify
from sympy_bela.kind import KindDispatcher

_unevaluated_Mul = _r._native_function(
    "_unevaluated_Mul", __import__("sys").modules[__name__]
)


def _mulsort(args):
    """Sort the list ``args`` in place by ``Basic.compare``, as SymPy's."""
    args.sort(key=_args_sortkey)


class Mul(Expr, AssocOp):
    __slots__ = ()
    is_Mul = True
    _kind_dispatcher = KindDispatcher("Mul_kind_dispatcher", commutative=True)

    __new__ = _m.mul_new

    def _new_rawargs(self, *args, reeval=True, **kwargs):
        return _m.new_rawargs(self, *args, reeval=reeval, **kwargs)

    _from_args = classmethod(_m.from_args)
    kind = property(_m.mul_kind)
    _mpc_ = property(_ev._mul_mpc)

    def _eval_is_commutative(self):
        return _m.args_commutative(self)

    def _eval_is_extended_positive(self):
        return _m.eval_fact(self, "extended_positive")

    def _eval_is_extended_negative(self):
        return _m.eval_fact(self, "extended_negative")

    def _eval_derivative(self, s):
        """The sum of the products with one factor differentiated."""
        args = self.args
        result = S.Zero
        for i, a in enumerate(args):
            if da := a.diff(s):
                term = S.One
                for factor in (*args[:i], da, *args[i + 1 :]):
                    term *= factor
                result += term
        return result

    @staticmethod
    def _combine_inverse(lhs, rhs):
        """``lhs/rhs``, treating the arguments like symbols, so that
        ``oo/oo`` is 1 and ``I`` is not ``sqrt(-1)``."""
        return _r._combine_inverse(sympify(lhs), sympify(rhs), False)


_r._native_install(Mul, "Mul")

# SymPy's ``mul``: the product by the class the arguments' handlers select.
mul = AssocOpDispatcher("mul")

# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.power")

expand_2arg = _r._native_function("expand_2arg", __import__("sys").modules[__name__])

prod = _r._native_function("prod", __import__("sys").modules[__name__])
