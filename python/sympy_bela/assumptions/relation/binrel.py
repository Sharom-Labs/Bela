"""``sympy.assumptions.relation.binrel``: binary relations
(``BinaryRelation``) and their applied form (``AppliedBinaryRelation``).
The built-in ones (``Q.eq``, ``Q.gt``, ...) are evaluated in Rust."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core._boolalg import Not

from .._keys import Q
from ..assume import AppliedPredicate, Predicate

__all__ = ["AppliedBinaryRelation", "BinaryRelation"]


def _info(pred):
    name = _r._predicate_name(pred)
    if name is None:
        return None
    return _r._binrel_info(name)


class BinaryRelation(Predicate):
    """Base class for the binary relational predicates: ``Q.eq``,
    ``Q.gt``, ...; unlike ``Eq`` or ``Gt`` they evaluate only through
    ``ask()``.

    >>> from sympy_bela.sympy import Q, ask, sin, cos
    >>> from sympy_bela.abc import x
    >>> Q.eq(sin(x)**2+cos(x)**2, 1)
    Q.eq(sin(x)**2 + cos(x)**2, 1)
    >>> ask(_)
    True
    """

    @property
    def is_reflexive(self):
        info = _info(self)
        return None if info is None else info[0]

    @property
    def is_symmetric(self):
        info = _info(self)
        return None if info is None else info[1]

    def __call__(self, *args):
        if not len(args) == 2:
            raise ValueError(
                f"Binary relation takes two arguments, but got {len(args)}."
            )
        return super().__call__(*args)

    @property
    def reversed(self):
        info = _info(self)
        if info is not None and info[2] is not None:
            return getattr(Q, info[2])
        return self if self.is_symmetric else None

    @property
    def negated(self):
        info = _info(self)
        if info is not None and info[3] is not None:
            return getattr(Q, info[3])
        return None


class AppliedBinaryRelation(AppliedPredicate):
    """A binary relation applied to two arguments, as ``Q.eq(x, y)``."""

    @property
    def lhs(self):
        """The left-hand side of the relation."""
        return self.arguments[0]

    @property
    def rhs(self):
        """The right-hand side of the relation."""
        return self.arguments[1]

    @property
    def reversed(self):
        """The relation with its sides swapped (``Q.lt(y, x)`` for
        ``Q.gt(x, y)``)."""
        revfunc = self.function.reversed
        if revfunc is None:
            return self
        return revfunc(self.rhs, self.lhs)

    @property
    def reversedsign(self):
        """The relation with the signs of both sides flipped
        (``Q.lt(-x, -y)`` for ``Q.gt(x, y)``)."""
        from sympy_bela.kind import BooleanKind

        revfunc = self.function.reversed
        if revfunc is None:
            return self
        if not any(side.kind is BooleanKind for side in self.arguments):
            return revfunc(-self.lhs, -self.rhs)
        return self

    @property
    def negated(self):
        neg_rel = self.function.negated
        if neg_rel is None:
            return Not(self, evaluate=False)
        return neg_rel(*self.arguments)

    def __bool__(self):
        from ..ask import ask

        ret = ask(self)
        if ret is None:
            raise TypeError(f"Cannot determine truth value of {self}")
        return ret


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(BinaryRelation, "BinaryRelation")
