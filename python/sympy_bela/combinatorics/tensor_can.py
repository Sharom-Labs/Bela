"""Canonicalization of tensor index permutations
(``sympy.combinatorics.tensor_can``), in Rust."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela.combinatorics.perm_groups  # noqa: F401  (registers the classes)

__all__ = [
    "bsgs_direct_product",
    "canonical_free",
    "canonicalize",
    "double_coset_can_rep",
    "dummy_sgs",
    "gens_products",
    "get_minimal_bsgs",
    "get_symmetric_group_sgs",
    "get_transversals",
    "perm_af_direct_product",
    "riemann_bsgs",
    "tensor_gens",
]


dummy_sgs = _r._native_function("dummy_sgs", sys.modules[__name__])


transversal2coset = _r._native_function("transversal2coset", sys.modules[__name__])


perm_af_direct_product = _r._native_function(
    "perm_af_direct_product", sys.modules[__name__]
)


bsgs_direct_product = _r._native_function("bsgs_direct_product", sys.modules[__name__])


get_symmetric_group_sgs = _r._native_function(
    "get_symmetric_group_sgs", sys.modules[__name__]
)


riemann_bsgs = _r._native_function("_slim_cb1_riemann_bsgs", sys.modules[__name__])()


get_transversals = _r._native_function("get_transversals", sys.modules[__name__])


_is_minimal_bsgs = _r._native_function("_is_minimal_bsgs", sys.modules[__name__])


get_minimal_bsgs = _r._native_function("get_minimal_bsgs", sys.modules[__name__])


tensor_gens = _r._native_function("tensor_gens", sys.modules[__name__])


gens_products = _r._native_function("gens_products", sys.modules[__name__])


canonical_free = _r._native_function("canonical_free", sys.modules[__name__])


double_coset_can_rep = _r._native_function(
    "double_coset_can_rep", sys.modules[__name__]
)


canonicalize = _r._native_function("canonicalize", sys.modules[__name__])
