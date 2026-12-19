//! The gcd of univariate polynomials over a rational function field
//! `K(t_1, ..., t_n)` with `K = ZZ` or `QQ`, computed fraction-free.
//!
//! The subresultant PRS over the field cancels a fraction after every
//! coefficient operation, and those fractions swell: the square-free part of
//! a degree-16 resultant over `ZZ(a, b)` took seconds. Here each polynomial
//! is scaled once by the lcm of its denominators into `ZZ[x, t_1, ..., t_n]`,
//! the gcd is taken there, and the result is made monic over the field.
//! A gcd over a field is unique once monic and the cofactors are exact
//! quotients, so this gives the same canonical result as the PRS.

use std::sync::Arc;

use crate::densebasic::dup_degree;
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::fields::SFrac;
use crate::rings::{Gen, MonomialOrder, PolyRing, SPoly};

use super::Gcd;

/// Inputs below this degree stay on the PRS, which is cheap there.
const MIN_DEGREE: i64 = 2;

/// `(h, cff, cfg)` for `f` and `g` over `k`, or `None` when `k` is not a
/// rational function field over `ZZ` or `QQ`, or an input is zero or too
/// small to gain; the caller's PRS handles those.
pub(super) fn cofactors(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Option<Gcd<Vec<Coef>>>> {
    let Dom::Frac(field) = k else {
        return Ok(None);
    };
    if !matches!(field.dom, Dom::ZZ | Dom::QQ)
        || dup_degree(f).min(dup_degree(g)) < MIN_DEGREE
        || !f.iter().chain(g).all(|c| matches!(c, Coef::Frac(_)))
    {
        return Ok(None);
    }
    // The field's ring with integer coefficients, and `ZZ[x, t...]`.
    let zfield = PolyRing::with_order(field.symbols.clone(), Dom::ZZ, field.order);
    let mut symbols = vec![Gen::fresh("x")];
    symbols.extend(field.symbols.iter().cloned());
    let ring = PolyRing::with_order(symbols, Dom::ZZ, MonomialOrder::Lex);
    let (ff, fd) = integral(f, &zfield, &ring)?;
    let (gg, gd) = integral(g, &zfield, &ring)?;
    // Anything this path cannot do is left to the PRS.
    let (h, cff, cfg) = match ff.cofactors(&gg) {
        Ok(r) => r,
        Err(PolyError::HeuristicGCDFailed) => {
            match crate::modulargcd::modgcd_multivariate(&ff, &gg) {
                Ok(r) => r,
                Err(_) => return Ok(None),
            }
        }
        Err(_) => return Ok(None),
    };
    // With f = F/fd, F = H*cff_Z and h = H/lc(H): f/h = cff_Z*lc(H)/fd.
    let h = coefficients(&h, &zfield);
    let lc = h[0].clone();
    let over = |p: Vec<SPoly>, scale: Option<&SPoly>, denom: &SPoly| -> PResult<Vec<Coef>> {
        p.into_iter()
            .map(|c| {
                let n = match scale {
                    Some(s) => c.mul(s),
                    None => c,
                };
                element(&n, denom, field)
            })
            .collect()
    };
    Ok(Some((
        over(h, None, &lc)?,
        over(coefficients(&cff, &zfield), Some(&lc), &fd)?,
        over(coefficients(&cfg, &zfield), Some(&lc), &gd)?,
    )))
}

/// `(F, d)` with `F` in `ring = ZZ[x, t...]` and `f = F/d`, where `d` in
/// `zfield = ZZ[t...]` is the lcm of the coefficients' denominators.
fn integral(
    f: &[Coef],
    zfield: &Arc<PolyRing>,
    ring: &Arc<PolyRing>,
) -> PResult<(SPoly, SPoly)> {
    let mut parts = Vec::with_capacity(f.len());
    let mut lcm = SPoly::one(zfield);
    for c in f {
        let Coef::Frac(c) = c else {
            unreachable!("checked by the caller")
        };
        let (n, d) = integral_fraction(c, zfield)?;
        if !d.is_one() && lcm.exquo(&d).is_err() {
            lcm = lcm.lcm(&d)?;
        }
        parts.push((n, d));
    }
    let degree = f.len() - 1;
    let mut terms = vec![];
    for (i, (n, d)) in parts.into_iter().enumerate() {
        if n.is_zero() {
            continue;
        }
        let n = if d == lcm { n } else { n.mul(&lcm.exquo(&d)?) };
        for (m, c) in n.terms.in_order() {
            let mut monom = Vec::with_capacity(m.len() + 1);
            monom.push(degree - i);
            monom.extend_from_slice(m);
            terms.push((monom, c.clone()));
        }
    }
    Ok((SPoly::from_terms(ring, terms), lcm))
}

/// `c = n/d` with `n` and `d` in `zfield = ZZ[t...]`.
fn integral_fraction(c: &SFrac, zfield: &Arc<PolyRing>) -> PResult<(SPoly, SPoly)> {
    if c.ring.dom == Dom::ZZ {
        return Ok((c.numer.set_ring(zfield)?, c.denom.set_ring(zfield)?));
    }
    // Over QQ: n/d = (N/a)/(D/b) = (b*N)/(a*D) with integers a and b.
    let (a, n) = c.numer.clear_denoms();
    let (b, d) = c.denom.clear_denoms();
    let (n, d) = (n.set_ring(zfield)?, d.set_ring(zfield)?);
    Ok((n.mul_ground(&b), d.mul_ground(&a)))
}

/// The coefficients of `p` in `ZZ[x, t...]`, leading first, as polynomials
/// in `zfield`.
fn coefficients(p: &SPoly, zfield: &Arc<PolyRing>) -> Vec<SPoly> {
    let degree = p.degree(0).max(0) as usize;
    let mut out = vec![SPoly::zero(zfield); degree + 1];
    for (m, c) in p.terms.in_order() {
        out[degree - m[0]].terms.insert(m[1..].to_vec(), c.clone());
    }
    out
}

/// The canonical field element `n/d`.
fn element(n: &SPoly, d: &SPoly, field: &Arc<PolyRing>) -> PResult<Coef> {
    let n = n.set_ring(field)?;
    let d = d.set_ring(field)?;
    Ok(Coef::Frac(Arc::new(SFrac::new(n, d)?)))
}

#[cfg(test)]
mod tests;
