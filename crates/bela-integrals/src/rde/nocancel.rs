//! The polynomial RDE `Dq + b*q == c` without cancellation: `deg(b)`
//! large, small, or equal to `deg(D) - 1`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::in_range;
use crate::risch::basics::{PolyOrExpr, derivation, derivation_of};
use crate::risch::poly as P;
use crate::risch::{DiffExt, RResult, RischError};

/// `Poly(coef*t**m, t, expand=False)`.
fn monomial(c: &Context, coef: &Expr, t: &Expr, m: i64) -> RResult<Poly> {
    let e = c.mul_(vec![coef.clone(), c.pow_(t, &c.int(m))]);
    Ok(P::poly1_noexpand(c, &e, t)?)
}

/// `c.as_poly(t).LC()`.
fn lc_t(c: &Context, p: &Poly, t: &Expr) -> RResult<Expr> {
    Ok(P::lc(c, &P::repoly(c, p, std::slice::from_ref(t))?))
}

/// `c - derivation(p, DE) - b*p`.
fn step(c: &Context, cc: &Poly, p: &Poly, b: &Poly, de: &mut DiffExt) -> RResult<Poly> {
    let d = derivation(c, p, de, false)?;
    Ok(P::sub(c, &P::sub(c, cc, &d)?, &P::mul(c, b, p)?)?)
}

/// `no_cancel_b_large(b, c, n, DE)`.
pub fn no_cancel_b_large(
    c: &Context,
    b: &Poly,
    cc: &Poly,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<Poly> {
    let t = de.t.clone();
    let mut q = P::poly_int(c, 0, &t)?;
    let (mut cc, mut n) = (cc.clone(), n.clone());
    while !P::is_zero(c, &cc) {
        let m = P::deg_in(&cc, &t)? - P::deg_in(b, &t)?;
        if !in_range(c, m, &n)? {
            return Err(RischError::NonElementary);
        }
        let coef = c.div_(&lc_t(c, &cc, &t)?, &lc_t(c, b, &t)?);
        let p = monomial(c, &coef, &t, m)?;
        q = P::add(c, &q, &p)?;
        n = c.int(m - 1);
        cc = step(c, &cc, &p, b, de)?;
    }
    Ok(q)
}

/// The result of `no_cancel_b_small`: a solution, or `(h, b0, c0)` with
/// `b0` and `c0` as polys in the monomial below (`None` when they aren't).
pub enum Small {
    Done(Poly),
    Reduce(Poly, Option<Poly>, Option<Poly>),
}

/// `no_cancel_b_small(b, c, n, DE)`.
pub fn no_cancel_b_small(
    c: &Context,
    b: &Poly,
    cc: &Poly,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<Small> {
    let t = de.t.clone();
    let mut q = P::poly_int(c, 0, &t)?;
    let (mut cc, mut n) = (cc.clone(), n.clone());
    while !P::is_zero(c, &cc) {
        let m = if n.is_zero() {
            0
        } else {
            P::deg_in(&cc, &t)? - P::deg_in(&de.d, &t)? + 1
        };
        if !in_range(c, m, &n)? {
            return Err(RischError::NonElementary);
        }
        let p = if m > 0 {
            let coef = c.div_(
                &lc_t(c, &cc, &t)?,
                &c.mul_(vec![c.int(m), lc_t(c, &de.d, &t)?]),
            );
            monomial(c, &coef, &t, m)?
        } else {
            if P::deg_in(b, &t)? != P::deg_in(&cc, &t)? {
                return Err(RischError::NonElementary);
            }
            if P::deg_in(b, &t)? == 0 {
                let tp = de.t_prev();
                let tps = std::slice::from_ref(&tp);
                return Ok(Small::Reduce(
                    q,
                    P::repoly_opt(c, b, tps)?,
                    P::repoly_opt(c, &cc, tps)?,
                ));
            }
            let coef = c.div_(&lc_t(c, &cc, &t)?, &lc_t(c, b, &t)?);
            P::poly1_noexpand(c, &coef, &t)?
        };
        q = P::add(c, &q, &p)?;
        n = c.int(m - 1);
        cc = step(c, &cc, &p, b, de)?;
    }
    Ok(Small::Done(q))
}

/// The result of `no_cancel_equal`: a solution, or `(h, m, C)`.
pub enum Equal {
    Done(Poly),
    Reduce(Poly, i64, Poly),
}

/// `no_cancel_equal(b, c, n, DE)`.
pub fn no_cancel_equal(
    c: &Context,
    b: &Poly,
    cc: &Poly,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<Equal> {
    let t = de.t.clone();
    let mut q = P::poly_int(c, 0, &t)?;
    let lc = c.cancel(
        &c.div_(&c.neg_(&lc_t(c, b, &t)?), &lc_t(c, &de.d, &t)?),
        &[],
    )?;
    let mm = match lc.as_number() {
        Some(crate::number::Number::Integer(i)) if !i.is_negative() && !i.is_zero() => {
            i.to_i64().unwrap_or(i64::MAX / 8)
        }
        _ => -1,
    };
    let (mut cc, mut n) = (cc.clone(), n.clone());
    while !P::is_zero(c, &cc) {
        let m = mm.max(P::deg_in(&cc, &t)? - P::deg_in(&de.d, &t)? + 1);
        if !in_range(c, m, &n)? {
            return Err(RischError::NonElementary);
        }
        let u = c.cancel(
            &c.add_(vec![
                c.mul_(vec![c.int(m), lc_t(c, &de.d, &t)?]),
                lc_t(c, b, &t)?,
            ]),
            &[],
        )?;
        if u.is_zero() {
            return Ok(Equal::Reduce(q, m, cc));
        }
        let p = if m > 0 {
            let coef = c.div_(&lc_t(c, &cc, &t)?, &u);
            PolyOrExpr::Poly(monomial(c, &coef, &t, m)?)
        } else {
            if P::deg_in(&cc, &t)? != P::deg_in(&de.d, &t)? - 1 {
                return Err(RischError::NonElementary);
            }
            PolyOrExpr::Expr(c.div_(&lc_t(c, &cc, &t)?, &lc_t(c, b, &t)?))
        };
        let pp = match &p {
            PolyOrExpr::Poly(p) => p.clone(),
            PolyOrExpr::Expr(e) => P::poly1(c, e, &t)?,
        };
        q = P::add(c, &q, &pp)?;
        n = c.int(m - 1);
        let d = derivation_of(c, &p, de, false)?;
        cc = P::sub(c, &P::sub(c, &cc, &d)?, &P::mul(c, b, &pp)?)?;
    }
    let _ = n;
    Ok(Equal::Done(q))
}
