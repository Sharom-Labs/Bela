//! Splitting factorizations (`splitfactor`, `splitfactor_sqf`) and the
//! canonical representation of a fraction.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::basics::{PolyOrExpr, derivation, derivation_basic, gcdex_diophantine};
use super::extension::DiffExt;
use super::poly as P;

fn inverses(c: &Context, ts: &[Expr]) -> Vec<Expr> {
    ts.iter().map(|x| c.div_(&c.one(), x)).collect()
}

/// `p.as_poly(*gens)` that must succeed (SymPy would fail on `None`
/// right after).
fn as_poly_req(c: &Context, p: &Poly, gens: &[Expr]) -> Result<Poly> {
    P::repoly(c, p, gens)
}

/// `splitfactor(p, DE, coefficientD, z)`: `(p_n, p_s)` with `p = p_n*p_s`,
/// `p_s` special and the square factors of `p_n` normal.
pub fn splitfactor(
    c: &Context,
    p: &Poly,
    de: &mut DiffExt,
    coefficient_d: bool,
    z: Option<&Expr>,
) -> Result<(Poly, Poly)> {
    let mut kinv = inverses(c, &de.t_below());
    if let Some(z) = z {
        kinv.push(z.clone());
    }
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let one = P::poly_dom(c, &c.one(), ts, &p.dom)?;
    let dp = derivation(c, p, de, coefficient_d)?;
    if P::is_zero(c, p) {
        return Ok((p.clone(), one));
    }
    if !P::has_any(c, p, ts) {
        let s = P::gcd(c, &as_poly_req(c, p, &kinv)?, &as_poly_req(c, &dp, &kinv)?)?;
        let s = P::repoly(c, &s, ts)?;
        let n = P::exquo(c, p, &s)?;
        return Ok((n, s));
    }
    if !P::is_zero(c, &dp) {
        let h = P::to_field(c, &P::gcd(c, p, &dp)?)?;
        let g = P::to_field(c, &P::gcd(c, p, &P::diff_in(c, p, &t)?)?)?;
        let s = P::exquo(c, &h, &g)?;
        if P::deg_in(&s, &t)? == 0 {
            return Ok((p.clone(), one));
        }
        let (n, sp) = splitfactor(c, &P::exquo(c, p, &s)?, de, coefficient_d, None)?;
        return Ok((n, P::mul(c, &sp, &s)?));
    }
    Ok((p.clone(), one))
}

/// The square-free factors `(N, S)` of `splitfactor_sqf`.
pub type SqfSplit = (Vec<(Poly, usize)>, Vec<(Poly, usize)>);

/// `splitfactor_sqf(p, DE, coefficientD, z, basic)`.
pub fn splitfactor_sqf(
    c: &Context,
    p: &Poly,
    de: &mut DiffExt,
    coefficient_d: bool,
    z: Option<&Expr>,
    basic: bool,
) -> Result<SqfSplit> {
    let below = de.t_below();
    let mut kkinv = inverses(c, &below);
    kkinv.extend(below);
    if let Some(z) = z {
        kkinv = vec![z.clone()];
    }
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    if P::is_zero(c, p) {
        return Ok((vec![(p.clone(), 1)], vec![]));
    }
    let p_sqf = P::sqf_list_include(c, p)?;
    let (mut nn, mut ss) = (vec![], vec![]);
    for (pi, i) in p_sqf {
        let dpi = if basic {
            let e = derivation_basic(c, &PolyOrExpr::Poly(pi.clone()), de, coefficient_d)?;
            P::poly(c, &e, &kkinv)?
        } else {
            as_poly_req(c, &derivation(c, &pi, de, coefficient_d)?, &kkinv)?
        };
        let si = P::gcd(c, &as_poly_req(c, &pi, &kkinv)?, &dpi)?;
        let si = P::repoly(c, &si, ts)?;
        let pi = P::repoly(c, &pi, ts)?;
        let si = P::repoly(c, &si, ts)?;
        let ni = P::exquo(c, &pi, &si)?;
        if !P::is_one(&si) {
            ss.push((si, i));
        }
        if !P::is_one(&ni) {
            nn.push((ni, i));
        }
    }
    Ok((nn, ss))
}

/// A fraction `(a, d)` of polys.
pub type Frac = (Poly, Poly);

/// `canonical_representation(a, d, DE)`: `(f_p, f_s, f_n)`, the
/// polynomial, special and normal parts of `a/d`.
pub fn canonical_representation(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
) -> Result<(Poly, Frac, Frac)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let l = P::poly(c, &c.div_(&c.one(), &P::lc(c, d)), ts)?;
    let (a, d) = (P::mul(c, a, &l)?, P::mul(c, d, &l)?);
    let (q, r) = P::div(c, &a, &d)?;
    let (dn, ds) = splitfactor(c, &d, de, false, None)?;
    let (b, cc) = gcdex_diophantine(
        c,
        &P::repoly(c, &dn, ts)?,
        &P::repoly(c, &ds, ts)?,
        &P::repoly(c, &r, ts)?,
    )?;
    let (b, cc) = (P::repoly(c, &b, ts)?, P::repoly(c, &cc, ts)?);
    Ok((q, (b, ds), (cc, dn)))
}
