//! The `densebasic` operations (`dfn!` declarations over the helpers
//! above).

use super::*;
use crate::error::NativeError;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

dfn!(DUP_LC, "densebasic", ctx, dup_LC(f: obj, K: obj) => lc(ctx, &f, &K); fast LC);
dfn!(DUP_TC, "densebasic", ctx, dup_TC(f: obj, K: obj) => tc(ctx, &f, &K); fast TC);
dfn!(POLY_LC, "densebasic", ctx, poly_LC(f: obj, K: obj) => lc(ctx, &f, &K); fast LC);
dfn!(POLY_TC, "densebasic", ctx, poly_TC(f: obj, K: obj) => tc(ctx, &f, &K); fast TC);
dfn!(DMP_GROUND_LC, "densebasic", ctx, dmp_ground_LC(f: obj, u: i64, K: obj) => ground_lc(ctx, &f, u, &K); fast GroundLC);
dfn!(DMP_GROUND_TC, "densebasic", ctx, dmp_ground_TC(f: obj, u: i64, K: obj) => ground_tc(ctx, &f, u, &K); fast GroundTC);
dfn!(DMP_TRUE_LT, "densebasic", ctx, dmp_true_LT(f: obj, u: i64, K: obj) => true_lt(ctx, &f, u, &K));
dfn!(DUP_DEGREE, "densebasic", ctx, dup_degree(f: obj) => {
    let n = items(ctx, &f)?.len() as i64;
    Ok::<_, NativeError>(deg((n > 0).then_some(n - 1)))
}; fast DupDegree);
dfn!(DMP_DEGREE, "densebasic", ctx, dmp_degree(f: obj, u: i64) => degree(ctx, &f, u).map(deg); fast DmpDegree);
dfn!(DMP_DEGREE_IN, "densebasic", ctx, dmp_degree_in(f: obj, j: i64, u: i64) => degree_in(ctx, &f, j, u));
dfn!(DMP_DEGREE_LIST, "densebasic", ctx, dmp_degree_list(f: obj, u: i64) => degree_list(ctx, &f, u));
dfn!(DUP_NTH, "densebasic", ctx, dup_nth(f: obj, n: i64, K: obj) => dup_nth(ctx, &f, n, &K));
dfn!(DMP_NTH, "densebasic", ctx, dmp_nth(f: obj, n: obj, u: i64, K: obj) => dmp_nth(ctx, &f, &n, u));
dfn!(DMP_GROUND_NTH, "densebasic", ctx, dmp_ground_nth(f: obj, N: obj, u: i64, K: obj) => ground_nth(ctx, &f, &N, u, &K));
dfn!(DMP_LIST_TERMS, "densebasic", ctx, dmp_list_terms(f: obj, u: i64, K: obj, order: opt = None) => list_terms(ctx, &f, u, &K, order));
dfn!(DMP_VALIDATE, "densebasic", ctx, dmp_validate(f: obj, K: opt = None) => validate(ctx, &f, K));
dfn!(DMP_ZERO_P, "densebasic", ctx, dmp_zero_p(f: obj, u: i64) => zero_p(ctx, &f, u); fast ZeroP);
dfn!(DMP_STRIP, "densebasic", ctx, dmp_strip(f: obj, u: i64) => strip_u(ctx, &f, u); fast Strip);
dfn!(DUP_REVERSE, "densebasic", ctx, dup_reverse(f: obj) => dup_reverse(ctx, &f));
dfn!(DUP_TO_TUPLE, "densebasic", ctx, dup_to_tuple(f: obj) => to_tuple(ctx, &f, 0));
dfn!(DMP_TO_TUPLE, "densebasic", ctx, dmp_to_tuple(f: obj, u: i64) => to_tuple(ctx, &f, u));
dfn!(DMP_ZERO, "densebasic", ctx, dmp_zero(u: i64) => zero(u); fast Zero);
dfn!(DMP_GROUND_P, "densebasic", ctx, dmp_ground_p(f: obj, c: opt, u: i64) => ground_p(ctx, &f, c.as_ref(), u); fast GroundP);
dfn!(DMP_ONE_P, "densebasic", ctx, dmp_one_p(f: obj, u: i64, K: obj) => ground_p(ctx, &f, Some(&kone(ctx, &K)?), u));
dfn!(DMP_GROUND, "densebasic", ctx, dmp_ground(c: obj, u: i64) => ground(ctx, &c, u); fast Ground);
dfn!(DMP_ONE, "densebasic", ctx, dmp_one(u: i64, K: obj) => ground(ctx, &kone(ctx, &K)?, u));
dfn!(DMP_ZEROS, "densebasic", ctx, dmp_zeros(n: i64, u: i64, K: obj) => zeros(ctx, n, u, &K));
dfn!(DMP_GROUNDS, "densebasic", ctx, dmp_grounds(c: obj, n: i64, u: i64) => grounds(ctx, &c, n, u));
dfn!(DMP_NEGATIVE_P, "densebasic", ctx, dmp_negative_p(f: obj, u: i64, K: obj) => sign_p(ctx, &f, u, &K, false));
dfn!(DMP_POSITIVE_P, "densebasic", ctx, dmp_positive_p(f: obj, u: i64, K: obj) => sign_p(ctx, &f, u, &K, true));
dfn!(DMP_NEST, "densebasic", ctx, dmp_nest(f: obj, l: i64, K: obj) => nest(ctx, &f, l));
dfn!(DMP_RAISE, "densebasic", ctx, dmp_raise(f: obj, l: i64, u: i64, K: obj) => raise(ctx, &f, l, u));
dfn!(DUP_DEFLATE, "densebasic", ctx, dup_deflate(f: obj, K: obj) => dup_deflate(ctx, &f));
dfn!(DMP_DEFLATE, "densebasic", ctx, dmp_deflate(f: obj, u: i64, K: obj) => dmp_deflate(ctx, &f, u, &K));
dfn!(DUP_MULTI_DEFLATE, "densebasic", ctx, dup_multi_deflate(polys: obj, K: obj) => dup_multi_deflate(ctx, &polys));
dfn!(DMP_MULTI_DEFLATE, "densebasic", ctx, dmp_multi_deflate(polys: obj, u: i64, K: obj) => dmp_multi_deflate(ctx, &polys, u, &K));
dfn!(DUP_INFLATE, "densebasic", ctx, dup_inflate(f: obj, m: i64, K: obj) => dup_inflate(ctx, &f, m, &K));
dfn!(DMP_INFLATE, "densebasic", ctx, dmp_inflate(f: obj, M: obj, u: i64, K: obj) => dmp_inflate(ctx, &f, &M, u, &K));
dfn!(DUP_TERMS_GCD, "densebasic", ctx, dup_terms_gcd(f: obj, K: obj) => dup_terms_gcd(ctx, &f));
dfn!(DMP_TERMS_GCD, "densebasic", ctx, dmp_terms_gcd(f: obj, u: i64, K: obj) => dmp_terms_gcd(ctx, &f, u, &K));
dfn!(DUP_SLICE, "densebasic", ctx, dup_slice(f: obj, m: i64, n: i64, K: obj) => dup_slice(ctx, &f, m, n, &K));
dfn!(DMP_SLICE, "densebasic", ctx, dmp_slice(f: obj, m: i64, n: i64, u: i64, K: obj) => dmp_slice_in(ctx, &f, m, n, 0, u, &K));
dfn!(DMP_SLICE_IN, "densebasic", ctx, dmp_slice_in(f: obj, m: i64, n: i64, j: i64, u: i64, K: obj) => dmp_slice_in(ctx, &f, m, n, j, u, &K));
dfn!(DUP_APPLY_PAIRS, "densebasic", ctx, dup_apply_pairs(f: obj, g: obj, h: obj, args: obj, K: obj) => dup_apply_pairs(ctx, &f, &g, &h, &args, &K));
dfn!(DMP_APPLY_PAIRS, "densebasic", ctx, dmp_apply_pairs(f: obj, g: obj, h: obj, args: obj, u: i64, K: obj) => dmp_apply_pairs(ctx, &f, &g, &h, &args, u, &K));
dfn!(DUP_FROM_DICT, "densebasic", ctx, dup_from_dict(f: obj, K: obj) => from_terms(ctx, &dict_terms(ctx, &f)?, 0, &kzero(ctx, &K)?));
dfn!(DUP_FROM_RAW_DICT, "densebasic", ctx, dup_from_raw_dict(f: obj, K: obj) => from_terms(ctx, &dict_terms(ctx, &f)?, 0, &kzero(ctx, &K)?));
dfn!(DMP_FROM_DICT, "densebasic", ctx, dmp_from_dict(f: obj, u: i64, K: obj) => from_terms(ctx, &dict_terms(ctx, &f)?, u, &kzero(ctx, &K)?));
dfn!(DUP_TO_DICT, "densebasic", ctx, dup_to_dict(f: obj, K: opt = None, zero: bool = false) => to_dict(ctx, &f, 0, K, zero));
dfn!(DUP_TO_RAW_DICT, "densebasic", ctx, dup_to_raw_dict(f: obj, K: opt = None, zero: bool = false) => to_raw_dict(ctx, &f, K, zero));
dfn!(DMP_TO_DICT, "densebasic", ctx, dmp_to_dict(f: obj, u: i64, K: opt = None, zero: bool = false) => to_dict(ctx, &f, u, K, zero));
dfn!(DMP_SWAP, "densebasic", ctx, dmp_swap(f: obj, i: obj, j: obj, u: i64, K: obj) => swap(ctx, &f, &i, &j, u, &K));
dfn!(DMP_PERMUTE, "densebasic", ctx, dmp_permute(f: obj, P: obj, u: i64, K: obj) => permute(ctx, &f, &P, u, &K));
dfn!(DMP_EXCLUDE, "densebasic", ctx, dmp_exclude(f: obj, u: i64, K: obj) => exclude(ctx, &f, u, &K));
dfn!(DMP_INCLUDE, "densebasic", ctx, dmp_include(f: obj, J: obj, u: i64, K: obj) => include(ctx, &f, &J, u, &K));
dfn!(DMP_INJECT, "densebasic", ctx, dmp_inject(f: obj, u: i64, K: obj, front: bool = false) => inject(ctx, &f, u, &K, front));
dfn!(DMP_EJECT, "densebasic", ctx, dmp_eject(f: obj, u: i64, K: obj, front: bool = false) => eject(ctx, &f, u, &K, front));
dfn!(DUP_NORMAL, "densebasic", ctx, dup_normal(f: obj, K: obj) => normal(ctx, &f, 0, &K));
dfn!(DMP_NORMAL, "densebasic", ctx, dmp_normal(f: obj, u: i64, K: obj) => normal(ctx, &f, u, &K));
dfn!(DUP_CONVERT, "densebasic", ctx, dup_convert(f: obj, K0: obj, K1: obj) => convert(ctx, &f, 0, &K0, &K1));
dfn!(DMP_CONVERT, "densebasic", ctx, dmp_convert(f: obj, u: i64, K0: obj, K1: obj) => convert(ctx, &f, u, &K0, &K1));
dfn!(DUP_FROM_SYMPY, "densebasic", ctx, dup_from_sympy(f: obj, K: obj) => from_sympy(ctx, &f, 0, &K));
dfn!(DMP_FROM_SYMPY, "densebasic", ctx, dmp_from_sympy(f: obj, u: i64, K: obj) => from_sympy(ctx, &f, u, &K));
