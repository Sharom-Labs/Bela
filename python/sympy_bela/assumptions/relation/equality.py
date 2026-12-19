"""``sympy.assumptions.relation.equality``: the binary relational
predicates ``Q.eq``, ``Q.ne``, ``Q.gt``, ``Q.ge``, ``Q.lt`` and ``Q.le``.
They evaluate in Rust with ``is_eq``, ``is_gt``, ... under the
assumptions; they have no handlers.
"""

from __future__ import annotations

from .binrel import BinaryRelation

__all__ = [
    "EqualityPredicate",
    "GreaterThanPredicate",
    "LessThanPredicate",
    "StrictGreaterThanPredicate",
    "StrictLessThanPredicate",
    "UnequalityPredicate",
]


class EqualityPredicate(BinaryRelation):
    """Binary predicate for ``==``.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.abc import x
    >>> ask(Q.eq(0*x, 0))
    True
    """

    name = "eq"
    handler = None  # Do not allow dispatching by this predicate


class UnequalityPredicate(BinaryRelation):
    """Binary predicate for ``!=``.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.abc import x
    >>> ask(Q.ne(x, x))
    False
    """

    name = "ne"
    handler = None


class StrictGreaterThanPredicate(BinaryRelation):
    """Binary predicate for ``>``.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.abc import x
    >>> ask(Q.gt(x, x))
    False
    """

    name = "gt"
    handler = None


class GreaterThanPredicate(BinaryRelation):
    """Binary predicate for ``>=``.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.abc import x
    >>> ask(Q.ge(x, x))
    True
    """

    name = "ge"
    handler = None


class StrictLessThanPredicate(BinaryRelation):
    """Binary predicate for ``<``.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.abc import x
    >>> ask(Q.lt(x, x))
    False
    """

    name = "lt"
    handler = None


class LessThanPredicate(BinaryRelation):
    """Binary predicate for ``<=``.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.abc import x
    >>> ask(Q.le(x, x))
    True
    """

    name = "le"
    handler = None


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(EqualityPredicate, "EqualityPredicate")


_r._native_install(GreaterThanPredicate, "GreaterThanPredicate")


_r._native_install(LessThanPredicate, "LessThanPredicate")


_r._native_install(StrictGreaterThanPredicate, "StrictGreaterThanPredicate")


_r._native_install(StrictLessThanPredicate, "StrictLessThanPredicate")


_r._native_install(UnequalityPredicate, "UnequalityPredicate")
