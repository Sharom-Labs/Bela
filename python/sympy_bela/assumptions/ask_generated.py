"""``sympy.assumptions.ask_generated``: the known facts between the unary
predicates, as CNF clauses over the bare predicates and as the
single-fact lookup table.

SymPy generates this module from ``facts.py``; bela computes the same
tables in Rust (``bela_assumptions::facts``) on first use.
"""

from __future__ import annotations

from functools import cache

import sympy_bela._sympy_bela as _r

from ._keys import Q
from .cnf import Literal  # noqa: F401

__all__ = [
    "get_all_known_facts",
    "get_all_known_matrix_facts",
    "get_all_known_number_facts",
    "get_known_facts_dict",
]


@cache
def get_known_facts_dict():
    """For each unary predicate, the predicates it implies and those it
    rejects."""
    return {
        getattr(Q, k): ({getattr(Q, n) for n in imp}, {getattr(Q, n) for n in rej})
        for k, imp, rej in _r._known_facts_dict()
    }


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

get_all_known_facts = _r._native_function("get_all_known_facts", _sys.modules[__name__])
get_all_known_matrix_facts = _r._native_function(
    "get_all_known_matrix_facts", _sys.modules[__name__]
)
get_all_known_number_facts = _r._native_function(
    "get_all_known_number_facts", _sys.modules[__name__]
)
