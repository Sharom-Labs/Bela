"""``sympy.assumptions.lra_satask``: ``ask`` for linear (in)equalities by
the SAT solver with the LRA theory solver, in Rust
(``bela_assumptions::lra_satask``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.logic.algorithms.lra_theory import UnhandledInput  # noqa: F401

from .assume import AppliedPredicate, global_assumptions  # noqa: F401

__all__ = ["lra_satask"]


extract_pred_from_old_assum = _r._native_function(
    "extract_pred_from_old_assum", __import__("sys").modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

lra_satask = _r._native_function("lra_satask", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
get_all_pred_and_expr_from_enc_cnf = _r._native_function(
    "get_all_pred_and_expr_from_enc_cnf", _sys.modules[__name__]
)
