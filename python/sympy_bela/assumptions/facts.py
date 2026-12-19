"""``sympy.assumptions.facts``: the known facts between the unary
predicates, and the functions computing the lookup tables of
``ask_generated`` from them (in Rust, ``bela_assumptions::facts``).
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core._boolalg import to_cnf  # noqa: F401
from sympy_bela.core.cache import cacheit

from ._keys import Q  # noqa: F401 -- live global read by the shared Rust operations

__all__ = [
    "ask_full_inference",
    "generate_known_facts_dict",
    "get_composite_predicates",
    "get_known_facts",
    "get_known_facts_keys",
    "get_matrix_facts",
    "get_number_facts",
    "single_fact_lookup",
]


get_known_facts = _r._native_function("get_known_facts", sys.modules[__name__])
get_number_facts = _r._native_function("get_number_facts", sys.modules[__name__])
get_matrix_facts = _r._native_function("get_matrix_facts", sys.modules[__name__])


ask_full_inference = _r._native_function(
    "ask_full_inference", __import__("sys").modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
get_composite_predicates = _r._native_function(
    "get_composite_predicates", sys.modules[__name__]
)
generate_known_facts_dict = _r._native_function(
    "generate_known_facts_dict", sys.modules[__name__]
)
single_fact_lookup = _r._native_function("single_fact_lookup", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
get_known_facts_keys = cacheit(
    _r._native_function("get_known_facts_keys", sys.modules[__name__])
)
