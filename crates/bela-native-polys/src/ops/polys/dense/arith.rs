//! `sympy.polys.densearith`: arithmetic of dense polynomials.

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::densearith as da;
use bela_polys::densebasic::Dmp;
use bela_polys::densesmall as ds;
use bela_polys::domain::{Coef, Dom, PResult};

use super::{dfn, euclid::raw_binary, mirror};
use crate::error::{NativeError, Result};

/// SymPy raises `ValueError` for a negative exponent.
fn pow_check(n: i64) -> Result<usize> {
    if n < 0 {
        return Err(NativeError::Core(Error::InvalidArgument(
            "Cannot raise polynomial to a negative power".into(),
        )));
    }
    Ok(n as usize)
}

/// Dense term addition and subtraction treat a zero coefficient as a no-op
/// before accessing the coefficient slot. A negative exponent with a nonzero
/// coefficient would access the list beyond its end.
fn term_index(i: i64, zero: bool) -> Result<usize> {
    if zero {
        return Ok(0);
    }
    usize::try_from(i).map_err(|_| Error::Index("list index out of range".into()).into())
}

fn dmp_term_is_zero(c: &Dmp, u: usize) -> bool {
    if u == 0 {
        c.leaf().first().is_none_or(|entry| entry.is_zero())
    } else {
        bela_polys::densebasic::dmp_zero_p(c, u - 1)
    }
}

dfn!(DUP_ADD_TERM, "densearith", ctx, dup_add_term(f: dup[K], c: coef[K], i: i64, K: dom) => da::dup_add_term(&f, &c, term_index(i, c.is_zero())?, &K); host => mirror::run(ctx, &K, &[&*f], &[&*c], |r, mut s| mirror::out(r.dup_term(mirror::take(&mut s), &c, i, false))); small(f: dup, c: coef) => term_index(i, c == 0).ok().and_then(|i| ds::dup_add_term(&f, c, i)));
dfn!(DMP_ADD_TERM, "densearith", ctx, dmp_add_term(f: dmp[u, K], c: term[u, K], i: i64, u: usize, K: dom) => da::dmp_add_term(&f, &c, term_index(i, dmp_term_is_zero(&c, u))?, u, &K));
dfn!(DUP_SUB_TERM, "densearith", ctx, dup_sub_term(f: dup[K], c: coef[K], i: i64, K: dom) => da::dup_sub_term(&f, &c, term_index(i, c.is_zero())?, &K); host => mirror::run(ctx, &K, &[&*f], &[&*c], |r, mut s| mirror::out(r.dup_term(mirror::take(&mut s), &c, i, true))); small(f: dup, c: coef) => term_index(i, c == 0).ok().and_then(|i| ds::dup_sub_term(&f, c, i)));
dfn!(DMP_SUB_TERM, "densearith", ctx, dmp_sub_term(f: dmp[u, K], c: term[u, K], i: i64, u: usize, K: dom) => da::dmp_sub_term(&f, &c, term_index(i, dmp_term_is_zero(&c, u))?, u, &K));
dfn!(DUP_MUL_TERM, "densearith", ctx, dup_mul_term(f: dup[K], c: coef[K], i: i64, K: dom) => {
    if f.is_empty() || c.is_zero() {
        Vec::new()
    } else {
        let i = usize::try_from(i).map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
        da::dup_mul_term(&f, &c, i, &K)
    }
}; host => usize::try_from(i).ok().and_then(|i| mirror::run(ctx, &K, &[&*f], &[&*c], |r, mut s| mirror::out(r.dup_mul_term(mirror::take(&mut s), &c, i)))); small(f: dup, c: coef) => usize::try_from(i).ok().and_then(|i| ds::dup_mul_term(&f, c, i)));
dfn!(DMP_MUL_TERM, "densearith", ctx, dmp_mul_term(f: dmp[u, K], c: term[u, K], i: usize, u: usize, K: dom) => da::dmp_mul_term(&f, &c, i, u, &K));
dfn!(DUP_ADD_GROUND, "densearith", ctx, dup_add_ground(f: dup[K], c: coef[K], K: dom) => da::dup_add_ground(&f, &c, &K); host => mirror::run(ctx, &K, &[&*f], &[&*c], |r, mut s| mirror::out(r.dup_term(mirror::take(&mut s), &c, 0, false))));
dfn!(DMP_ADD_GROUND, "densearith", ctx, dmp_add_ground(f: dmp[u, K], c: coef[K], u: usize, K: dom) => da::dmp_add_ground(&f, &c, u, &K); host => mirror::tree::run(ctx, &K, &[&*f], &[&*c], u, mirror::tree::Operation::AddGround));
dfn!(DUP_SUB_GROUND, "densearith", ctx, dup_sub_ground(f: dup[K], c: coef[K], K: dom) => da::dup_sub_ground(&f, &c, &K); host => mirror::run(ctx, &K, &[&*f], &[&*c], |r, mut s| mirror::out(r.dup_term(mirror::take(&mut s), &c, 0, true))));
dfn!(DMP_SUB_GROUND, "densearith", ctx, dmp_sub_ground(f: dmp[u, K], c: coef[K], u: usize, K: dom) => da::dmp_sub_ground(&f, &c, u, &K); host => mirror::tree::run(ctx, &K, &[&*f], &[&*c], u, mirror::tree::Operation::SubGround));
dfn!(DUP_MUL_GROUND, "densearith", ctx, dup_mul_ground(f: dup[K], c: coef[K], K: dom) => da::dup_mul_ground(&f, &c, &K); host => mirror::run(ctx, &K, &[&*f], &[&*c], |r, mut s| mirror::out(r.dup_mul_ground(mirror::take(&mut s), &c))); small(f: dup, c: coef) => ds::dup_mul_ground(&f, c); fast MulGround);
dfn!(DMP_MUL_GROUND, "densearith", ctx, dmp_mul_ground(f: dmp[u, K], c: coef[K], u: usize, K: dom) => da::dmp_mul_ground(&f, &c, u, &K); host => mirror::tree::run(ctx, &K, &[&*f], &[&*c], u, mirror::tree::Operation::MulGround); small(f: dup, c: coef) => if u == 0 { ds::dup_mul_ground(&f, c) } else { None });
dfn!(DUP_QUO_GROUND, "densearith", ctx, dup_quo_ground(f: dup[K], c: coef[K], K: dom) => da::dup_quo_ground(&f, &c, &K));
dfn!(DMP_QUO_GROUND, "densearith", ctx, dmp_quo_ground(f: dmp[u, K], c: coef[K], u: usize, K: dom) => da::dmp_quo_ground(&f, &c, u, &K));
dfn!(DUP_EXQUO_GROUND, "densearith", ctx, dup_exquo_ground(f: dup[K], c: coef[K], K: dom) => da::dup_exquo_ground(&f, &c, &K).map_err(|e| super::ground_quotient_err(ctx, &Dmp::L(f.clone()), &c, &K, e)));
dfn!(DMP_EXQUO_GROUND, "densearith", ctx, dmp_exquo_ground(f: dmp[u, K], c: coef[K], u: usize, K: dom) => da::dmp_exquo_ground(&f, &c, u, &K).map_err(|e| super::ground_quotient_err(ctx, &f, &c, &K, e)));
dfn!(DUP_LSHIFT, "densearith", ctx, dup_lshift(f: dup[K], n: obj, K: dom) => da::dup_lshift(&f, lshift_count(ctx, &f, &n)?, &K));
dfn!(DUP_RSHIFT, "densearith", ctx, dup_rshift(f: dup[K], n: obj, K: dom) => rshift(ctx, &f, &n)?);

/// `n` of `f + [K.zero]*n`: a count below one repeats nothing; a count
/// past an index-sized integer is Python's OverflowError, and one too
/// large to allocate its MemoryError.
fn lshift_count(
    ctx: &crate::context::Ctx<'_>,
    f: &[bela_polys::domain::Coef],
    n: &crate::value::Value,
) -> Result<usize> {
    use num_traits::{Signed, ToPrimitive};
    let n = ctx.host.index_integer(n)?.to_big();
    if f.is_empty() || !n.is_positive() {
        return Ok(0);
    }
    let Some(n) = n.to_i64() else {
        return Err(NativeError::Core(Error::Overflow(
            "cannot fit 'int' into an index-sized integer".into(),
        )));
    };
    if n > 1 << 32 {
        return Err(NativeError::Core(Error::Memory));
    }
    Ok(n as usize)
}

/// `f[:-n]`, with Python's slice bounds (`f[:-0]` is empty).
fn rshift(
    ctx: &crate::context::Ctx<'_>,
    f: &[bela_polys::domain::Coef],
    n: &crate::value::Value,
) -> Result<Vec<bela_polys::domain::Coef>> {
    use num_traits::{Signed, ToPrimitive, Zero};
    let n = ctx.host.index_integer(n)?.to_big();
    let len = f.len();
    let end = if n.is_zero() {
        0
    } else if n.is_positive() {
        len.saturating_sub(n.to_usize().unwrap_or(usize::MAX))
    } else {
        (-n).to_usize().unwrap_or(usize::MAX).min(len)
    };
    Ok(f[..end].to_vec())
}
dfn!(DUP_ABS, "densearith", ctx, dup_abs(f: dup[K], K: dom) => da::dup_abs(&f, &K); host => mirror::run(ctx, &K, &[&*f], &[], |r, mut s| mirror::out(Ok(r.dup_abs(mirror::take(&mut s))))); small(f: dup) => ds::dup_abs(&f));
dfn!(DMP_ABS, "densearith", ctx, dmp_abs(f: dmp[u, K], u: usize, K: dom) => da::dmp_abs(&f, u, &K); host => mirror::tree::run(ctx, &K, &[&*f], &[], u, mirror::tree::Operation::Abs));
dfn!(DUP_NEG, "densearith", ctx, dup_neg(f: dup[K], K: dom) => da::dup_neg(&f, &K); host => mirror::run(ctx, &K, &[&*f], &[], |r, mut s| mirror::out(r.dup_neg(mirror::take(&mut s)))); small(f: dup) => ds::dup_neg(&f));
dfn!(DMP_NEG, "densearith", ctx, dmp_neg(f: dmp[u, K], u: usize, K: dom) => da::dmp_neg(&f, u, &K); host => mirror::tree::run(ctx, &K, &[&*f], &[], u, mirror::tree::Operation::Neg); small(f: dup) => if u == 0 { ds::dup_neg(&f) } else { None });
dfn!(DUP_ADD, "densearith", ctx, dup_add(f: dup[K], g: dup[K], K: dom) => da::dup_add(&f, &g, &K); host => mirror::run(ctx, &K, &[&*f, &*g], &[], |r, mut s| { let f = mirror::take(&mut s); mirror::out(r.dup_add(f, mirror::take(&mut s))) }); small(f: dup, g: dup) => ds::dup_add(&f, &g); fast Add);
dfn!(DMP_ADD, "densearith", ctx, dmp_add(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_add(&f, &g, u, &K); host => mirror::tree::run(ctx, &K, &[&*f, &*g], &[], u, mirror::tree::Operation::Add); small(f: dup, g: dup) => if u == 0 { ds::dup_add(&f, &g) } else { None });
dfn!(DUP_SUB, "densearith", ctx, dup_sub(f: dup[K], g: dup[K], K: dom) => da::dup_sub(&f, &g, &K); host => mirror::run(ctx, &K, &[&*f, &*g], &[], |r, mut s| { let f = mirror::take(&mut s); mirror::out(r.dup_sub(f, mirror::take(&mut s))) }); small(f: dup, g: dup) => ds::dup_sub(&f, &g); fast Sub);
dfn!(DMP_SUB, "densearith", ctx, dmp_sub(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_sub(&f, &g, u, &K); host => mirror::tree::run(ctx, &K, &[&*f, &*g], &[], u, mirror::tree::Operation::Sub); small(f: dup, g: dup) => if u == 0 { ds::dup_sub(&f, &g) } else { None });
dfn!(DUP_ADD_MUL, "densearith", ctx, dup_add_mul(f: dup[K], g: dup[K], h: dup[K], K: dom) => da::dup_add_mul(&f, &g, &h, &K));
dfn!(DMP_ADD_MUL, "densearith", ctx, dmp_add_mul(f: dmp[u, K], g: dmp[u, K], h: dmp[u, K], u: usize, K: dom) => da::dmp_add_mul(&f, &g, &h, u, &K));
dfn!(DUP_SUB_MUL, "densearith", ctx, dup_sub_mul(f: dup[K], g: dup[K], h: dup[K], K: dom) => da::dup_sub_mul(&f, &g, &h, &K));
dfn!(DMP_SUB_MUL, "densearith", ctx, dmp_sub_mul(f: dmp[u, K], g: dmp[u, K], h: dmp[u, K], u: usize, K: dom) => da::dmp_sub_mul(&f, &g, &h, u, &K));
dfn!(DUP_MUL, "densearith", ctx, dup_mul(f: dup[K], g: dup[K], K: dom) => da::dup_mul(&f, &g, &K); host => mirror::run(ctx, &K, &[&*f, &*g], &[], |r, mut s| { let f = mirror::take(&mut s); mirror::out(r.dup_mul(f, mirror::take(&mut s))) }); small(f: dup, g: dup) => ds::dup_mul(&f, &g));
dfn!(DMP_MUL, "densearith", ctx, dmp_mul(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_mul(&f, &g, u, &K); host => mirror::tree::run(ctx, &K, &[&*f, &*g], &[], u, mirror::tree::Operation::Mul); small(f: dup, g: dup) => if u == 0 { ds::dup_mul(&f, &g) } else { None });
dfn!(DUP_SQR, "densearith", ctx, dup_sqr(f: dup[K], K: dom) => da::dup_sqr(&f, &K); host => mirror::run(ctx, &K, &[&*f], &[], |r, mut s| mirror::out(r.dup_sqr(mirror::take(&mut s)))); small(f: dup) => ds::dup_sqr(&f));
dfn!(DMP_SQR, "densearith", ctx, dmp_sqr(f: dmp[u, K], u: usize, K: dom) => da::dmp_sqr(&f, u, &K); host => mirror::tree::run(ctx, &K, &[&*f], &[], u, mirror::tree::Operation::Sqr));
dfn!(DUP_POW, "densearith", ctx, dup_pow(f: dup[K], n: i64, K: dom) => pow_check(n).map(|n| da::dup_pow(&f, n, &K)); host => mirror::run(ctx, &K, &[&*f], &[], |r, mut s| mirror::out(r.dup_pow(mirror::take(&mut s), n))); small(f: dup) => usize::try_from(n).ok().and_then(|n| ds::dup_pow(&f, n)));
dfn!(DMP_POW, "densearith", ctx, dmp_pow(f: dmp[u, K], n: i64, u: usize, K: dom) => pow_check(n).map(|n| da::dmp_pow(&f, n, u, &K)); host => mirror::tree::run(ctx, &K, &[&*f], &[], u, mirror::tree::Operation::Pow(n)));
dfn!(DUP_PDIV, "densearith", ctx, dup_pdiv(f: dup[K], g: dup[K], K: dom) => da::dup_pdiv(&f, &g, &K));
dfn!(DUP_PREM, "densearith", ctx, dup_prem(f: dup[K], g: dup[K], K: dom) => da::dup_prem(&f, &g, &K));
dfn!(DUP_PQUO, "densearith", ctx, dup_pquo(f: dup[K], g: dup[K], K: dom) => da::dup_pquo(&f, &g, &K));
dfn!(DUP_PEXQUO, "densearith", ctx, dup_pexquo(f: dup[K], g: dup[K], K: dom) => da::dup_pexquo(&f, &g, &K).map_err(|e| super::dense_quotient_err(ctx, &Dmp::L(f.clone()), &Dmp::L(g.clone()), &K, e)));
dfn!(DMP_PDIV, "densearith", ctx, dmp_pdiv(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_pdiv(&f, &g, u, &K));
dfn!(DMP_PREM, "densearith", ctx, dmp_prem(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_prem(&f, &g, u, &K));
dfn!(DMP_PQUO, "densearith", ctx, dmp_pquo(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_pquo(&f, &g, u, &K));
dfn!(DMP_PEXQUO, "densearith", ctx, dmp_pexquo(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_pexquo(&f, &g, u, &K).map_err(|e| super::dense_quotient_err(ctx, &f, &g, &K, e)));
pub static DUP_RR_DIV: crate::Op =
    raw_binary("dup_rr_div", "sympy.polys.densearith.dup_rr_div", |c, a| {
        division_with_origin(c, a, da::dup_rr_div)
    });
pub static DUP_FF_DIV: crate::Op =
    raw_binary("dup_ff_div", "sympy.polys.densearith.dup_ff_div", |c, a| {
        division_with_origin(c, a, da::dup_ff_div)
    });
type DenseDivision = fn(&[Coef], &[Coef], &Dom) -> PResult<(Vec<Coef>, Vec<Coef>)>;

fn division_with_origin(
    c: &crate::Ctx<'_>,
    a: &crate::Args,
    compute: DenseDivision,
) -> crate::Result<crate::Value> {
    use super::IntoVal;
    let k = crate::ops::polys::domains::dom(c, &a.value(2))?;
    let original = a.value(0);
    let f = super::dup_in(c, &original, &k)?;
    let g = super::dup_in(c, &a.value(1), &k)?;
    let (q, r) = compute(&f, &g, &k).map_err(super::perr)?;
    // With no subtraction the remainder is the original dividend.
    let r = if q.is_empty() && r == f {
        original
    } else {
        r.val(c, Some(&k))?
    };
    Ok(crate::Value::Tuple(vec![q.val(c, Some(&k))?, r]))
}
dfn!(DMP_RR_DIV, "densearith", ctx, dmp_rr_div(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_rr_div(&f, &g, u, &K));
dfn!(DMP_FF_DIV, "densearith", ctx, dmp_ff_div(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_ff_div(&f, &g, u, &K));
dfn!(DUP_DIV, "densearith", ctx, dup_div(f: dup[K], g: dup[K], K: dom) => da::dup_div(&f, &g, &K));
dfn!(DUP_REM, "densearith", ctx, dup_rem(f: dup[K], g: dup[K], K: dom) => da::dup_rem(&f, &g, &K));
dfn!(DUP_QUO, "densearith", ctx, dup_quo(f: dup[K], g: dup[K], K: dom) => da::dup_quo(&f, &g, &K));
dfn!(DUP_EXQUO, "densearith", ctx, dup_exquo(f: dup[K], g: dup[K], K: dom) => da::dup_exquo(&f, &g, &K).map_err(|e| super::dense_quotient_err(ctx, &Dmp::L(f.clone()), &Dmp::L(g.clone()), &K, e)));
dfn!(DMP_DIV, "densearith", ctx, dmp_div(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_div(&f, &g, u, &K));
dfn!(DMP_REM, "densearith", ctx, dmp_rem(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_rem(&f, &g, u, &K));
dfn!(DMP_QUO, "densearith", ctx, dmp_quo(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_quo(&f, &g, u, &K));
dfn!(DMP_EXQUO, "densearith", ctx, dmp_exquo(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => da::dmp_exquo(&f, &g, u, &K).map_err(|e| super::dense_quotient_err(ctx, &f, &g, &K, e)));
dfn!(DUP_MAX_NORM, "densearith", ctx, dup_max_norm(f: dup[K], K: dom) => da::dup_max_norm(&f, &K); host => mirror::run(ctx, &K, &[&*f], &[], |r, mut s| Ok(r.dup_max_norm(mirror::take(&mut s)))); small(f: dup) => ds::dup_max_norm(&f));
dfn!(DMP_MAX_NORM, "densearith", ctx, dmp_max_norm(f: dmp[u, K], u: usize, K: dom) => da::dmp_max_norm(&f, u, &K); host => mirror::tree::norms::run(ctx, &K, &f, u, mirror::tree::norms::Norm::Maximum));
dfn!(DUP_L1_NORM, "densearith", ctx, dup_l1_norm(f: dup[K], K: dom) => da::dup_l1_norm(&f, &K); host => mirror::run(ctx, &K, &[&*f], &[], |r, mut s| r.dup_l1_norm(mirror::take(&mut s))));
dfn!(DMP_L1_NORM, "densearith", ctx, dmp_l1_norm(f: dmp[u, K], u: usize, K: dom) => da::dmp_l1_norm(&f, u, &K); host => mirror::tree::norms::run(ctx, &K, &f, u, mirror::tree::norms::Norm::L1));
dfn!(DUP_L2_NORM_SQUARED, "densearith", ctx, dup_l2_norm_squared(f: dup[K], K: dom) => da::dup_l2_norm_squared(&f, &K); host => mirror::run(ctx, &K, &[&*f], &[], |r, mut s| r.dup_l2_norm_squared(mirror::take(&mut s))));
dfn!(DMP_L2_NORM_SQUARED, "densearith", ctx, dmp_l2_norm_squared(f: dmp[u, K], u: usize, K: dom) => da::dmp_l2_norm_squared(&f, u, &K); host => mirror::tree::norms::run(ctx, &K, &f, u, mirror::tree::norms::Norm::L2Squared));
dfn!(DUP_EXPAND, "densearith", ctx, dup_expand(polys: dups[K], K: dom) => da::dup_expand(&polys, &K));
dfn!(DMP_EXPAND, "densearith", ctx, dmp_expand(polys: dmps[u, K], u: usize, K: dom) => da::dmp_expand(&polys, u, &K));
