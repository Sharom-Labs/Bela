"""SymPy's ``sympy.core.relational``: equalities and inequalities.

The constructors and methods are Rust (``sympy_bela._sympy_bela.core.relational``),
bound here to SymPy's classes.
"""

from __future__ import annotations

import sys
from typing import ClassVar

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.relational as _rel
from sympy_bela._sympy_bela.core.relational import (  # noqa: F401
    _BOOLEAN_RELATIONAL,
    _IS_EQ,
    _rebuild_logic,
)
from sympy_bela.core._boolalg import Boolean
from sympy_bela.core.evalf import EvalfMixin
from sympy_bela.core.expr import _NoAttr
from sympy_bela.core.expr._chains import _HINT, allow_intermediate_truth


class Relational(Boolean, EvalfMixin):
    """A relation between two expressions: ``Eq``, ``Ne``, ``Lt``, ``Le``,
    ``Gt`` and ``Ge``. ``Relational(a, b, op)`` picks the class by its
    operator string."""

    __slots__ = ()
    is_Relational = True
    ValidRelationOperator: ClassVar[dict] = {}
    rel_op = ""

    __new__ = _rel.relational_new
    lhs = property(lambda self: self.args[0])
    rhs = property(lambda self: self.args[1])
    reversed = _r.Base._reversed
    reversedsign = _r.Base._reversedsign
    negated = _r.Base._negated
    canonical = _r.Base._canonical
    weak = _r.Base._weak
    strict = _r.Base._strict

    def __bool__(self):
        if allow_intermediate_truth(self, sys._getframe().f_back):
            return True
        try:
            return _rel.relational_bool(self)
        except TypeError as error:
            # Preserve the established exception text for compatibility.
            error.add_note(_HINT)
            raise

    def __reduce__(self):
        return _rel.logic_reduce(self)

    # Ahead of the native ``Base._evalf`` (another signature) in the MRO.
    _evalf = EvalfMixin._evalf

    # `diff(rel, x)` is an unevaluated Derivative.
    diff = _NoAttr()
    is_comparable = False
    as_real_imag = _NoAttr()
    as_numer_denom = _NoAttr()


_r._native_install(Relational, "Relational")


Rel = Relational


class Equality(Relational):
    """``Eq(lhs, rhs)``: evaluates to ``true`` or ``false`` when SymPy's
    ``is_eq`` decides it."""

    __slots__ = ()
    rel_op = "=="
    is_Equality = True

    __new__ = _rel.equality_new

    def _eval_rewrite_as_Add(self, L, R, evaluate=True, **kwargs):
        """``Eq(L, R).rewrite(Add)``: ``L - R`` (deprecated in SymPy 1.13)."""
        return _rel.rewrite_as_add(self, L, R, evaluate)


class Unequality(Relational):
    """``Ne(lhs, rhs)``."""

    __slots__ = ()
    rel_op = "!="

    __new__ = _rel.unequality_new


class _Inequality(Relational):
    __slots__ = ()

    __new__ = _rel.inequality_new


class _Greater(_Inequality):
    __slots__ = ()

    gts = property(lambda self: self.args[0])
    lts = property(lambda self: self.args[1])


class _Less(_Inequality):
    __slots__ = ()

    gts = property(lambda self: self.args[1])
    lts = property(lambda self: self.args[0])


class GreaterThan(_Greater):
    """``lhs >= rhs``."""

    __slots__ = ()
    rel_op = ">="


class LessThan(_Less):
    """``lhs <= rhs``."""

    __slots__ = ()
    rel_op = "<="


class StrictGreaterThan(_Greater):
    """``lhs > rhs``."""

    __slots__ = ()
    rel_op = ">"


class StrictLessThan(_Less):
    """``lhs < rhs``."""

    __slots__ = ()
    rel_op = "<"


Eq = Equality
Ne = Unequality
Ge = GreaterThan
Le = LessThan
Gt = StrictGreaterThan
Lt = StrictLessThan


Relational.ValidRelationOperator.update(
    {
        None: Equality,
        "==": Equality,
        "eq": Equality,
        "!=": Unequality,
        "<>": Unequality,
        "ne": Unequality,
        ">=": GreaterThan,
        "ge": GreaterThan,
        "<=": LessThan,
        "le": LessThan,
        ">": StrictGreaterThan,
        "gt": StrictGreaterThan,
        "<": StrictLessThan,
        "lt": StrictLessThan,
    }
)


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.operations")

# SymPy's three-valued comparisons (computed in Rust; bela/relational.py).
from sympy_bela import _sympy_bela as _cm4
from sympy_bela.relational import is_eq, is_ge, is_gt, is_le, is_lt, is_neq  # noqa: F401

_cm4._native_install(Equality, "Equality")
del _cm4
