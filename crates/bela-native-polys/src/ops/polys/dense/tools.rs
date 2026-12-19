//! `sympy.polys.densetools`: integration, differentiation, evaluation,
//! contents, composition and other tools for dense polynomials.

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::densebasic::Dmp;
use bela_polys::densesmall as ds;
use bela_polys::densetools as dt;
use bela_polys::domain::{Coef, Dom, PResult, PolyError};

use super::{Lower, dfn, mirror};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

/// `dup_eval(f, a, K)` at a non-zero Python `float` point over `ZZ` or
/// `QQ`, where SymPy's loop (`result = K.zero; result *= a; result += c`)
/// works on the float as given: over `ZZ` Python's `int`/`float`
/// arithmetic (a `float`), over `QQ` `PythonMPQ`'s refusal of a `float`.
/// None for the general path (an empty `QQ` polynomial, other values).
fn dup_eval_float(f: &Value, a: &Value, k: &Dom) -> Option<Result<Value>> {
    let Value::Float(x) = a else {
        return None;
    };
    let (Value::List(items) | Value::Tuple(items)) = f else {
        return None;
    };
    if *x == 0.0 {
        return None;
    }
    match k {
        Dom::QQ if !items.is_empty() => Some(Err(NativeError::Core(Error::Type(
            "unsupported operand type(s) for *=: 'PythonMPQ' and 'float'".into(),
        )))),
        Dom::ZZ if items.is_empty() => Some(Ok(Value::int(0))),
        Dom::ZZ => {
            // Exactly representable `int`s only (Python rounds larger ones
            // itself, or overflows).
            let mut result = 0.0f64;
            for c in items {
                let c = match c {
                    Value::Bool(b) => f64::from(u8::from(*b)),
                    Value::Int(n) => {
                        let v = n.to_f64();
                        if v.is_nan() || v.abs() >= 9_007_199_254_740_992.0 {
                            return None;
                        }
                        v
                    }
                    _ => return None,
                };
                result = result * x + c;
            }
            Some(Ok(Value::Float(result)))
        }
        _ => None,
    }
}

fn domain_error(msg: String) -> NativeError {
    NativeError::Core(Error::Polynomial(format!("DomainError: {msg}")))
}

fn multivariate(msg: &str) -> NativeError {
    NativeError::Core(Error::Polynomial(format!(
        "MultivariatePolynomialError: {msg}"
    )))
}

/// The error of `K.revert`, with `Field.revert`'s or `Ring.revert`'s message.
pub(super) fn revert_err(e: PolyError, k: &Dom) -> NativeError {
    match e {
        PolyError::NotReversible => NativeError::Core(Error::Polynomial(format!(
            "NotReversible: {}",
            if k.is_field() {
                "zero is not reversible"
            } else {
                "only units are reversible in a ring"
            }
        ))),
        e => super::perr(e),
    }
}

/// A variable index `0 <= j <= u`.
fn var(j: i64, u: usize) -> Result<usize> {
    if j < 0 || j as usize > u {
        return Err(NativeError::Core(Error::Index(format!(
            "0 <= j <= {u} expected, got {j}"
        ))));
    }
    Ok(j as usize)
}

/// `dmp_eval(f, a, u, K)`: a ground element for `u == 0`.
fn eval(f: &Dmp, a: &Coef, u: usize, k: &Dom) -> Lower {
    if u == 0 {
        Lower::Ground(dt::dup_eval(f.leaf(), a, k))
    } else {
        Lower::Poly(dt::dmp_eval(f, a, u, k))
    }
}

fn eval_in(f: &Dmp, a: &Coef, j: i64, u: usize, k: &Dom) -> Result<PResult<Lower>> {
    let j = var(j, u)?;
    if u == 0 {
        return Ok(Ok(eval(f, a, u, k)));
    }
    Ok(dt::dmp_eval_in(f, a, j, u, k).map(Lower::Poly))
}

fn eval_tail(f: &Dmp, a: &[Coef], u: usize, k: &Dom) -> Lower {
    if a.len() > u {
        Lower::Ground(dt::dmp_eval_tail_ground(f, a, u, k))
    } else {
        Lower::Poly(dt::dmp_eval_tail(f, a, u, k))
    }
}

fn diff_eval_in(f: &Dmp, m: usize, a: &Coef, j: i64, u: usize, k: &Dom) -> Result<PResult<Lower>> {
    if j > u as i64 {
        return Err(NativeError::Core(Error::Index(format!(
            "-{u} <= j < {u} expected, got {j}"
        ))));
    }
    let j = var(j, u)?;
    if j == 0 {
        let d = dt::dmp_diff(f, m, u, k);
        return Ok(Ok(eval(&d, a, u, k)));
    }
    Ok(dt::dmp_diff_eval_in(f, m, a, j, u, k).map(Lower::Poly))
}

fn clear_denoms<T>(
    ctx: &Ctx<'_>,
    k1: Option<Value>,
    run: impl FnOnce(Option<&Dom>) -> T,
) -> Result<T> {
    match k1 {
        None => Ok(run(None)),
        Some(k1) => {
            let d = super::super::domains::dom(ctx, &k1)?;
            Ok(run(Some(&d)))
        }
    }
}

fn integration_with_order(
    ctx: &Ctx<'_>,
    k: &Dom,
    f: &Value,
    order: i64,
    u: usize,
) -> Option<Result<Value>> {
    if order <= 0 {
        Some(Ok(f.clone()))
    } else {
        mirror::tree::integration::run(ctx, k, f, order as usize, 0, u)
    }
}

dfn!(DUP_INTEGRATE, "densetools", ctx, dup_integrate(f: dup[K], m: i64, K: dom) => dt::dup_integrate(&f, m as usize, &K); host => integration_with_order(ctx, &K, &f, m, 0));
dfn!(DMP_INTEGRATE, "densetools", ctx, dmp_integrate(f: dmp[u, K], m: i64, u: usize, K: dom) => dt::dmp_integrate(&f, m as usize, u, &K); host => integration_with_order(ctx, &K, &f, m, u));
dfn!(DMP_INTEGRATE_IN, "densetools", ctx, dmp_integrate_in(f: dmp[u, K], m: usize, j: i64, u: usize, K: dom) => {
    if j < 0 || j as usize > u {
        return Err(NativeError::Core(Error::Index(format!(
            "0 <= j <= u expected, got u = {u}, j = {j}"
        ))));
    }
    dt::dmp_integrate_in(&f, m, j as usize, u, &K)
}; host => if j >= 0 && j as usize <= u { mirror::tree::integration::run(ctx, &K, &f, m, j as usize, u) } else { None });
dfn!(DUP_DIFF, "densetools", ctx, dup_diff(f: dup[K], m: i64, K: dom) => dt::dup_diff(&f, m as usize, &K); host => if m <= 0 { Some(Ok((*f).clone())) } else { mirror::run(ctx, &K, &[&*f], &[], |r, mut s| mirror::out(r.dup_diff(mirror::take(&mut s), m))) }; small(f: dup) => ds::dup_diff(&f, m as usize));
dfn!(DMP_DIFF, "densetools", ctx, dmp_diff(f: dmp[u, K], m: i64, u: usize, K: dom) => dt::dmp_diff(&f, m as usize, u, &K); host => if m <= 0 { Some(Ok((*f).clone())) } else { mirror::tree::calculus::diff(ctx, &K, &f, m as usize, 0, u) });
dfn!(DMP_DIFF_IN, "densetools", ctx, dmp_diff_in(f: dmp[u, K], m: usize, j: i64, u: usize, K: dom) =>
    dt::dmp_diff_in(&f, m, var(j, u)?, u, &K); host => var(j, u).ok().and_then(|j| mirror::tree::calculus::diff(ctx, &K, &f, m, j, u)));
dfn!(DUP_EVAL, "densetools", ctx, dup_eval(f: dup[K], a: coef[K], K: dom) => dt::dup_eval(&f, &a, &K); host => dup_eval_float(&f, &a, &K).or_else(|| mirror::run(ctx, &K, &[&*f], &[&*a], |r, mut s| r.dup_eval(mirror::take(&mut s), &a))); small(f: dup, a: coef) => ds::dup_eval(&f, a); fast Eval);
dfn!(DMP_EVAL, "densetools", ctx, dmp_eval(f: dmp[u, K], a: coef[K], u: usize, K: dom) => eval(&f, &a, u, &K); host => mirror::tree::calculus::eval(ctx, &K, &f, &a, 0, u));
dfn!(DMP_EVAL_IN, "densetools", ctx, dmp_eval_in(f: dmp[u, K], a: coef[K], j: i64, u: usize, K: dom) => eval_in(&f, &a, j, u, &K)?; host => var(j, u).ok().and_then(|j| mirror::tree::calculus::eval(ctx, &K, &f, &a, j, u)));
dfn!(DMP_EVAL_TAIL, "densetools", ctx, dmp_eval_tail(f: dmp[u, K], A: coefs[K], u: usize, K: dom) => eval_tail(&f, &A, u, &K));
dfn!(DMP_DIFF_EVAL_IN, "densetools", ctx, dmp_diff_eval_in(f: dmp[u, K], m: usize, a: coef[K], j: i64, u: usize, K: dom) =>
    diff_eval_in(&f, m, &a, j, u, &K)?);
dfn!(DUP_TRUNC, "densetools", ctx, dup_trunc(f: dup[K], p: coef[K], K: dom) => dt::dup_trunc(&f, &p, &K));
dfn!(DMP_TRUNC, "densetools", ctx, dmp_trunc(f: dmp[u, K], p: obj, u: usize, K: dom) => {
    let p = super::dmp_in(ctx, &p, u.saturating_sub(1), &K)?;
    dt::dmp_trunc(&f, &p, u, &K)
});
dfn!(DMP_GROUND_TRUNC, "densetools", ctx, dmp_ground_trunc(f: dmp[u, K], p: coef[K], u: usize, K: dom) => dt::dmp_ground_trunc(&f, &p, u, &K));
dfn!(DUP_MONIC, "densetools", ctx, dup_monic(f: dup[K], K: dom) => dt::dup_monic(&f, &K).map_err(|e| {
    let lc = bela_polys::densebasic::dup_lc(&f, &K);
    super::ground_quotient_err(ctx, &Dmp::L(f.clone()), &lc, &K, e)
}));
dfn!(DMP_GROUND_MONIC, "densetools", ctx, dmp_ground_monic(f: dmp[u, K], u: usize, K: dom) => dt::dmp_ground_monic(&f, u, &K).map_err(|e| {
    let lc = bela_polys::densebasic::dmp_ground_lc(&f, u, &K);
    super::ground_quotient_err(ctx, &f, &lc, &K, e)
}));
dfn!(DUP_CONTENT, "densetools", ctx, dup_content(f: dup[K], K: dom) => dt::dup_content(&f, &K));
dfn!(DMP_GROUND_CONTENT, "densetools", ctx, dmp_ground_content(f: dmp[u, K], u: usize, K: dom) => dt::dmp_ground_content(&f, u, &K));
dfn!(DUP_PRIMITIVE, "densetools", ctx, dup_primitive(f: dup[K], K: dom) => dt::dup_primitive(&f, &K));
dfn!(DMP_GROUND_PRIMITIVE, "densetools", ctx, dmp_ground_primitive(f: dmp[u, K], u: usize, K: dom) => dt::dmp_ground_primitive(&f, u, &K));
dfn!(DUP_EXTRACT, "densetools", ctx, dup_extract(f: dup[K], g: dup[K], K: dom) => dt::dup_extract(&f, &g, &K));
dfn!(DMP_GROUND_EXTRACT, "densetools", ctx, dmp_ground_extract(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => dt::dmp_ground_extract(&f, &g, u, &K));
dfn!(DUP_REAL_IMAG, "densetools", ctx, dup_real_imag(f: dup[K], K: dom) => {
    if K != Dom::ZZ && K != Dom::QQ {
        return Err(domain_error(format!(
            "computing real and imaginary parts is not supported over {}",
            K.name()
        )));
    }
    dt::dup_real_imag(&f, &K)
});
dfn!(DUP_MIRROR, "densetools", ctx, dup_mirror(f: dup[K], K: dom) => dt::dup_mirror(&f, &K));
dfn!(DUP_SCALE, "densetools", ctx, dup_scale(f: dup[K], a: coef[K], K: dom) => dt::dup_scale(&f, &a, &K));
dfn!(DUP_SHIFT, "densetools", ctx, dup_shift(f: dup[K], a: coef[K], K: dom) => dt::dup_shift(&f, &a, &K));
dfn!(DMP_SHIFT, "densetools", ctx, dmp_shift(f: dmp[u, K], a: coefs[K], u: usize, K: dom) => dt::dmp_shift(&f, &a, u, &K));
dfn!(DUP_TRANSFORM, "densetools", ctx, dup_transform(f: dup[K], p: dup[K], q: dup[K], K: dom) => dt::dup_transform(&f, &p, &q, &K));
dfn!(DUP_COMPOSE, "densetools", ctx, dup_compose(f: obj, g: obj, K: dom) => super::composition::compose(ctx, &f, &g, 0, &K)?);
dfn!(DMP_COMPOSE, "densetools", ctx, dmp_compose(f: obj, g: obj, u: i64, K: dom) => super::composition::compose(ctx, &f, &g, u, &K)?);
dfn!(DUP_DECOMPOSE, "densetools", ctx, dup_decompose(f: dup[K], K: dom) => dt::dup_decompose(&f, &K));
dfn!(DUP_SIGN_VARIATIONS, "densetools", ctx, dup_sign_variations(f: dup[K], K: dom) => dt::dup_sign_variations(&f, &K));
dfn!(DUP_CLEAR_DENOMS, "densetools", ctx, dup_clear_denoms(f: dup[K0], K0: dom, K1: opt = None, convert: bool = false) =>
    clear_denoms(ctx, K1, |k1| dt::dup_clear_denoms(&f, &K0, k1, convert))?);
dfn!(DMP_CLEAR_DENOMS, "densetools", ctx, dmp_clear_denoms(f: dmp[u, K0], u: usize, K0: dom, K1: opt = None, convert: bool = false) =>
    clear_denoms(ctx, K1, |k1| dt::dmp_clear_denoms(&f, u, &K0, k1, convert))?);
dfn!(DUP_REVERT, "densetools", ctx, dup_revert(f: obj, n: obj, K: dom) => {
    super::reversion::polynomial(ctx, &f, &n, &K)?
});
dfn!(DMP_REVERT, "densetools", ctx, dmp_revert(f: obj, g: obj, u: usize, K: dom) => {
    if u != 0 {
        return Err(multivariate(&Value::Tuple(vec![f.into_owned(), g.into_owned()]).py_str()?));
    }
    super::reversion::polynomial(ctx, &f, &g, &K)?
});
dfn!(DMP_LIFT, "densetools", ctx, dmp_lift(f: dmp[u, K], u: usize, K: dom) => bela_polys::factorization::dmp_lift(&f, u, &K));
dfn!(DMP_ALG_INJECT, "densetools", ctx, dmp_alg_inject(f: dmp[u, K], u: usize, K: dom) => {
    let (g, v, k2) = bela_polys::factorization::dmp_alg_inject(&f, u, &K).map_err(super::perr)?;
    (g, v, k2)
});
