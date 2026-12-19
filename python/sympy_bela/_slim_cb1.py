"""Private adapters for the shared CB1 combinatorics kernels."""

import sys

from sympy_bela import _sympy_bela as _r

fg_word = _r._native_function("fg_word", sys.modules[__name__])
comb_util = _r._native_function("comb_util", sys.modules[__name__])
fp_order = _r._native_function("fp_order", sys.modules[__name__])
fp_is_infinite = _r._native_function("fp_is_infinite", sys.modules[__name__])
fp_finite_index_subgroup = _r._native_function(
    "fp_finite_index_subgroup", sys.modules[__name__]
)
fp_most_frequent_generator = _r._native_function(
    "fp_most_frequent_generator", sys.modules[__name__]
)
fp_random = _r._native_function("fp_random", sys.modules[__name__])
fp_perm_images = _r._native_function("fp_perm_images", sys.modules[__name__])
fp_contains = _r._native_function("fp_contains", sys.modules[__name__])
fp_low_index = _r._native_function("fp_low_index", sys.modules[__name__])
fp_simplify = _r._native_function("fp_simplify", sys.modules[__name__])
fp_reidemeister = _r._native_function("fp_reidemeister", sys.modules[__name__])
fp_perm_presentation = _r._native_function(
    "fp_perm_presentation", sys.modules[__name__]
)
fp_strong_presentation = _r._native_function(
    "fp_strong_presentation", sys.modules[__name__]
)
ct_new = _r._native_function("ct_new", sys.modules[__name__])
ct = _r._native_function("ct", sys.modules[__name__])
rw_new = _r._native_function("rw_new", sys.modules[__name__])
rw = _r._native_function("rw", sys.modules[__name__])
comb_cycle_entries = _r._native_function("comb_cycle_entries", sys.modules[__name__])
comb_cycle_call = _r._native_function("comb_cycle_call", sys.modules[__name__])
comb_cycle_list = _r._native_function("comb_cycle_list", sys.modules[__name__])
comb_cycle_repr = _r._native_function("comb_cycle_repr", sys.modules[__name__])
comb_perm_new = _r._native_function("comb_perm_new", sys.modules[__name__])
comb_perm_af_new = _r._native_function("comb_perm_af_new", sys.modules[__name__])
comb_perm = _r._native_function("comb_perm", sys.modules[__name__])
comb_perm2 = _r._native_function("comb_perm2", sys.modules[__name__])
comb_af = _r._native_function("comb_af", sys.modules[__name__])
comb_af_pow = _r._native_function("comb_af_pow", sys.modules[__name__])
hom_new = _r._native_function("hom_new", sys.modules[__name__])
hom = _r._native_function("hom", sys.modules[__name__])
hom_homomorphism = _r._native_function("hom_homomorphism", sys.modules[__name__])
hom_check = _r._native_function("hom_check", sys.modules[__name__])
hom_isomorphism = _r._native_function("hom_isomorphism", sys.modules[__name__])
comb_group = _r._native_function("comb_group", sys.modules[__name__])
comb_orbit = _r._native_function("comb_orbit", sys.modules[__name__])
comb_orbit_fn = _r._native_function("comb_orbit_fn", sys.modules[__name__])
comb_distinct_primes_lemma = _r._native_function(
    "comb_distinct_primes_lemma", sys.modules[__name__]
)
comb_testutil = _r._native_function("comb_testutil", sys.modules[__name__])
comb_subset = _r._native_function("comb_subset", sys.modules[__name__])
_slim_cb1_gray_new = _r._native_function("_slim_cb1_gray_new", sys.modules[__name__])
_slim_cb1_gray_query = _r._native_function(
    "_slim_cb1_gray_query", sys.modules[__name__]
)
_slim_cb1_gray_iter = _r._native_function("_slim_cb1_gray_iter", sys.modules[__name__])
_slim_cb1_gray_next = _r._native_function("_slim_cb1_gray_next", sys.modules[__name__])
comb_group_new = _r._native_function("comb_group_new", sys.modules[__name__])
comb_group_get = _r._native_function("comb_group_get", sys.modules[__name__])
comb_group_set = _r._native_function("comb_group_set", sys.modules[__name__])
_slim_cb1_galois_search = _r._native_function(
    "_slim_cb1_galois_search", sys.modules[__name__]
)
comb_partitions = _r._native_function("comb_partitions", sys.modules[__name__])
comb_poly_minlex = _r._native_function("comb_poly_minlex", sys.modules[__name__])
comb_poly_array_form = _r._native_function(
    "comb_poly_array_form", sys.modules[__name__]
)
comb_poly_edges = _r._native_function("comb_poly_edges", sys.modules[__name__])
comb_poly_rotate = _r._native_function("comb_poly_rotate", sys.modules[__name__])
comb_poly_solid = _r._native_function("comb_poly_solid", sys.modules[__name__])
_slim_cb1_riemann_bsgs = _r._native_function(
    "_slim_cb1_riemann_bsgs", sys.modules[__name__]
)

_slim_cb1_prufer_new = _r._native_function(
    "_slim_cb1_prufer_new", sys.modules[__name__]
)
_slim_cb1_prufer_query = _r._native_function(
    "_slim_cb1_prufer_query", sys.modules[__name__]
)
