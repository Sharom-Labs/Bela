//! Integration in a primitive monomial (`Dt` in `k`):
//! `integrate_primitive_polynomial` and `integrate_primitive`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::basics::{derivation, frac_in, subs_seq};
use super::extension::DiffExt;
use super::hermite::hermite_reduce;
use super::nonelementary::non_elementary_integral;
use super::poly as P;
use super::residue::{residue_reduce, residue_reduce_derivation, residue_reduce_to_basic};
use super::split::Frac;
use super::{RResult, RischError};
use crate::prde::limited::limited_integrate;

/// `integrate_primitive_polynomial(p, DE)`: `(q, r, b)` with `r = p - Dq`
/// in `k` if `b`, else nonelementary.
pub fn integrate_primitive_polynomial(
    c: &Context,
    p: &Poly,
    de: &mut DiffExt,
) -> RResult<(Poly, Poly, bool)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let zero = P::poly_int(c, 0, &t)?;
    let mut q = P::poly_int(c, 0, &t)?;
    if !P::has_any(c, p, ts) {
        return Ok((zero, p.clone(), true));
    }
    let mut p = p.clone();
    loop {
        if !P::has_any(c, &p, ts) {
            return Ok((q, p, true));
        }
        let (dta, dtb) = frac_in(c, &P::ex(c, &de.d), &de.t_prev(), false, false)?;
        let a = P::lc(c, &p);
        let rv = de.with_decrement(|de| -> RResult<Option<(Frac, Vec<Poly>)>> {
            let lt = de.t.clone();
            let (aa, ad) = frac_in(c, &a, &lt, false, false)?;
            match limited_integrate(c, &aa, &ad, &[(dta.clone(), dtb.clone())], de) {
                Ok(r) => Ok(r),
                Err(RischError::NonElementary) => Ok(None),
                Err(e) => Err(e),
            }
        })?;
        let Some(((ba, bd), cs)) = rv else {
            return Ok((q, p, false));
        };
        let m = P::deg_in(&p, &t)?;
        let c0 = P::repoly(c, &cs[0], ts)?;
        let tm1 = P::poly(c, &c.div_(&c.pow_(&t, &c.int(m + 1)), &c.int(m + 1)), ts)?;
        let bq = P::poly(c, &c.div_(&P::ex(c, &ba), &P::ex(c, &bd)), ts)?;
        let tm = P::poly(c, &c.pow_(&t, &c.int(m)), ts)?;
        let q0 = P::add(c, &P::mul(c, &c0, &tm1)?, &P::mul(c, &bq, &tm)?)?;
        p = P::sub(c, &p, &derivation(c, &q0, de, false)?)?;
        q = P::add(c, &q, &q0)?;
    }
}

/// `(g[0]*Dg[1] ... )`: `a/d - Dg1 - Dg2` as a cancelled expression.
pub(crate) fn remainder(
    c: &Context,
    a: &Poly,
    d: &Poly,
    g1: &Frac,
    g2: &super::residue::LogPart,
    de: &mut DiffExt,
    z: &Expr,
) -> RResult<Expr> {
    let dg = P::sub(
        c,
        &P::mul(c, &g1.1, &derivation(c, &g1.0, de, false)?)?,
        &P::mul(c, &g1.0, &derivation(c, &g1.1, de, false)?)?,
    )?;
    let dg = c.div_(&P::ex(c, &dg), &P::ex(c, &P::pow(c, &g1.1, 2)));
    let rd = residue_reduce_derivation(c, g2, de, z)?;
    Ok(c.cancel(
        &c.add_(vec![
            c.div_(&P::ex(c, a), &P::ex(c, d)),
            c.neg_(&dg),
            c.neg_(&rd),
        ]),
        &[],
    )?)
}

/// `h[0]/h[1] - residue_reduce_derivation(g2) + r[0]/r[1]`, cancelled.
pub(crate) fn reduced_part(
    c: &Context,
    h: &Frac,
    r: &Frac,
    g2: &super::residue::LogPart,
    de: &mut DiffExt,
    z: &Expr,
) -> RResult<Expr> {
    let rd = residue_reduce_derivation(c, g2, de, z)?;
    Ok(c.cancel(
        &c.add_(vec![
            c.div_(&P::ex(c, &h.0), &P::ex(c, &h.1)),
            c.neg_(&rd),
            c.div_(&P::ex(c, &r.0), &P::ex(c, &r.1)),
        ]),
        &[],
    )?)
}

/// `integrate_primitive(a, d, DE, z)`: `(g, i, b)` with `i = f - Dg` in
/// `k` if `b`, else a `NonElementaryIntegral`.
pub fn integrate_primitive(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
) -> RResult<(Expr, Expr, bool)> {
    let z = crate::given_or_dummy(c, z, "z")?;
    let s = de.backsub_pairs(c)?;
    let (g1, h, r) = hermite_reduce(c, a, d, de)?;
    let (g2, b) = residue_reduce(c, &h.0, &h.1, de, Some(&z), true)?;
    let g1e = c.div_(&P::ex(c, &g1.0), &P::ex(c, &g1.1));
    if !b {
        let i = remainder(c, a, d, &g1, &g2, de, &z)?;
        let i = subs_seq(c, &c.cancel(&i, &[])?, &s)?;
        let i = non_elementary_integral(c, &i, &de.x)?;
        let g = c.add_(vec![
            subs_seq(c, &g1e, &s)?,
            residue_reduce_to_basic(c, &g2, de, &z)?,
        ]);
        return Ok((g, i, b));
    }
    let p = reduced_part(c, &h, &r, &g2, de, &z)?;
    let p = P::as_poly(c, &p, std::slice::from_ref(&de.t))?.ok_or_else(|| {
        crate::error::Error::Attribute("'NoneType' object has no attribute 'expr'".into())
    })?;
    let (q, i, b) = integrate_primitive_polynomial(c, &p, de)?;
    let ret = c.add_(vec![
        subs_seq(c, &c.add_(vec![g1e, P::ex(c, &q)]), &s)?,
        residue_reduce_to_basic(c, &g2, de, &z)?,
    ]);
    let i = if !b {
        non_elementary_integral(c, &subs_seq(c, &c.cancel(&P::ex(c, &i), &[])?, &s)?, &de.x)?
    } else {
        c.cancel(&P::ex(c, &i), &[])?
    };
    Ok((ret, i, b))
}
