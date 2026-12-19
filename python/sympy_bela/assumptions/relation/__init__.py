"""Binary relational predicates (``Q.eq``, ``Q.gt``, ...); unlike ``Eq``
and ``Gt`` they never evaluate on creation, only through ``ask()``."""

__all__ = ["AppliedBinaryRelation", "BinaryRelation"]

from .binrel import AppliedBinaryRelation, BinaryRelation
