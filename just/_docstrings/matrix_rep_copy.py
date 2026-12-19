"""Retained representation constructor used by native mutable copies."""

from .matrix_delete import PRIVATE_FUNCTIONS as _PREVIOUS

PRIVATE_FUNCTIONS = dict(_PREVIOUS)
PRIVATE_FUNCTIONS["sympy.matrices.repmatrix"] = (
    *_PREVIOUS.get("sympy.matrices.repmatrix", ()),
    "MutableRepMatrix._fromrep",
    "RepMatrix._eval_iter_items",
)
PRIVATE_FUNCTIONS["sympy.matrices.immutable"] = (
    *_PREVIOUS.get("sympy.matrices.immutable", ()),
    "ImmutableDenseMatrix._fromrep",
    "ImmutableSparseMatrix._fromrep",
)
