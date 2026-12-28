"""SymPy's ``sympy.core.expr``: ``Expr``, the algebraic expressions."""

from __future__ import annotations

import sys
from typing import ClassVar

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.expr as _e
import sympy_bela._sympy_bela.core.operations as _ops
import sympy_bela._sympy_bela.core.sympify as _sy
from sympy_bela._sympy_bela.core.expr import (  # noqa: F401
    _corem,
    _mag,
    _NoAttr,
    _numeric_parts,
    _pow_mod,
)
from sympy_bela.core.basic import Atom, Basic
from sympy_bela.core.evalf import EvalfMixin

# The shared native operation.
unchanged = _r._native_function("unchanged", sys.modules[__name__])


class Expr(Basic, EvalfMixin):
    """An algebraic expression, as SymPy's ``Expr``."""

    __slots__ = ()
    is_scalar = True  # its own derivative is 1
    # The priority `call_highest_priority` compares: a class with a higher
    # one handles binary operations with Expr itself.
    _op_priority = 10.0
    _add_handler = property(_ops._add_handler)
    _mul_handler = property(_ops._mul_handler)
    # Ahead of the native ``Base._evalf`` (another signature) in the MRO.
    _evalf = EvalfMixin._evalf
    _from_mpmath = staticmethod(_sy._from_mpmath)

    def fps(self, x=None, x0=0, dir=1, hyper=True, order=4, rational=True, full=False):
        """``fps(self, x, x0, dir, hyper, order, rational, full)``."""
        from sympy_bela.series.formal import fps

        return fps(self, x, x0, dir, hyper, order, rational, full)

    def __format__(self, format_spec):
        return _e.format(self, format_spec)

    def __trunc__(self):
        return _e.trunc(self)

    __abs__ = _e._abs_method()

    def __mod__(self, other):
        return _e.binary(self, other, "%", False)

    def __rmod__(self, other):
        return _e.binary(self, other, "%", True)

    def __floordiv__(self, other):
        return _e.binary(self, other, "//", False)

    def __rfloordiv__(self, other):
        return _e.binary(self, other, "//", True)

    def __divmod__(self, other):
        return _e.binary(self, other, "divmod", False)

    def __rdivmod__(self, other):
        return _e.binary(self, other, "divmod", True)

    # __lt__, __le__, __gt__ and __ge__: Base's native comparison slot
    # (the relational, then the comparison-chain protocol of `_chains`).

    def __float__(self) -> float:
        return _e.to_float(self)

    def __complex__(self) -> complex:
        return _e.to_complex(self)

    def __int__(self) -> int:
        return _e.to_int(self)

    def _random(self, n=None, re_min=-1, im_min=-1, re_max=1, im_max=1):
        """The value of ``self`` at a random complex point (real and
        imaginary parts in the bounds), or None if it has no significance
        there."""
        return _e.random_eval(self, n, re_min, im_min, re_max, im_max)

    @property
    def is_comparable(self) -> bool:
        """True for a real number whose value can be computed."""
        return _e.is_comparable(self)

    _eval_is_comparable = _e.is_comparable

    _EXPAND_DEFAULTS: ClassVar[dict] = {
        "deep": True,
        "modulus": None,
        "power_base": True,
        "power_exp": True,
        "mul": True,
        "log": True,
        "multinomial": True,
        "basic": True,
    }

    def _eval_interval(self, x, a, b):
        """``self`` at ``x = b`` minus at ``x = a`` (by limits where it isn't
        defined there; ``a`` or ``b`` None for no limit)."""
        import sympy_bela._sympy_bela.functions.elementary as _el

        return _el.piecewise_eval_interval(self, x, a, b)

    # -- coefficients and decompositions (ported from sympy/core/expr.py) --

    def as_coefficients_dict(self, *syms):
        return _e.as_coefficients_dict(self, syms)

    def as_two_terms(self):
        return S.Zero, self

    def _eval_nseries(self, x, n, logx, cdir=0):
        return _e.eval_nseries(self, x, n, logx, cdir)

    def _eval_as_leading_term(self, x, logx, cdir):
        return _e.eval_as_leading_term(self, x, logx, cdir)

    def __round__(self, n=None):
        return self.round(n)


# expand, series, as_leading_term, leadterm, ratsimp, radsimp, nsimplify,
# powsimp, collect, gammasimp, combsimp, trigsimp, limit: shared native
# operations.
_r._native_install(Expr, "Expr")


class AtomicExpr(Atom, Expr):
    __slots__ = ()

    def _eval_derivative(self, s):
        return S.One if self == s else S.Zero


class UnevaluatedExpr(Expr):
    """An expression that is not evaluated unless released: ``x*(1/x)`` is
    1, but ``x*UnevaluatedExpr(1/x)`` stays a product; ``doit()`` releases
    it."""

    __slots__ = ()
    __new__ = _e.unevaluated_expr_new


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core._boolalg")
__import__("sympy_bela.core.function")
from sympy_bela.core.singleton import S

_r._native_install(UnevaluatedExpr, "UnevaluatedExpr")


class ExprBuilder:
    pass


_r._native_install(ExprBuilder, "ExprBuilder")
