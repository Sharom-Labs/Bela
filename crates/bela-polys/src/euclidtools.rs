//! Euclidean algorithms, GCDs, LCMs and polynomial remainder sequences, from
//! `sympy/polys/euclidtools.py`.
//!
//! Dense univariate ZZ GCD can use certified modular images before the
//! heuristic GCD. Resultants default to subresultant PRS.

pub mod source;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::Signed as _;

use crate::densearith::{
    dmp_div, dmp_max_norm, dmp_mul, dmp_mul_ground, dmp_mul_term, dmp_neg, dmp_pow, dmp_prem,
    dmp_quo, dmp_quo_ground, dmp_sub, dup_div, dup_max_norm, dup_mul, dup_mul_ground, dup_neg,
    dup_prem, dup_quo, dup_quo_ground, dup_rem, dup_sub_mul,
};
use crate::densebasic::{
    Dmp, dmp_convert, dmp_degree, dmp_ground, dmp_ground_lc, dmp_inflate, dmp_lc,
    dmp_multi_deflate, dmp_one, dmp_one_p, dmp_zero, dmp_zero_p, dup_convert, dup_degree, dup_lc,
};
use crate::densetools::{
    dmp_clear_denoms, dmp_diff, dmp_eval, dmp_ground_extract, dmp_ground_monic,
    dmp_ground_primitive, dmp_ground_trunc, dup_clear_denoms, dup_diff, dup_eval, dup_extract,
    dup_monic, dup_primitive,
};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::integer_backend::{self, GcdMode, IntegerPoly};
use crate::intgcd::gcd as igcd;

/// A gcd with its cofactors: `(h, cff, cfg)`.
mod fraction_field;
mod gaussian;
pub(crate) mod modgcd_zz;
#[doc(hidden)]
pub mod modres;
mod modres_multi;
mod number_field;

pub type Gcd<P> = (P, P, P);

// -- extended Euclid ----------------------------------------------------------------

/// `dup_half_gcdex(f, g, K)`: `(s, h)` with `s*f = h (mod g)`, over a field.
pub fn dup_half_gcdex(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<(Vec<Coef>, Vec<Coef>)> {
    if !k.is_field() {
        return Err(PolyError::Domain(format!(
            "Cannot compute half extended GCD over {}",
            k.name()
        )));
    }
    let (mut f, mut g) = (f.to_vec(), g.to_vec());
    let (mut a, mut b) = (vec![k.one()], vec![]);
    while !g.is_empty() {
        let (q, r) = dup_div(&f, &g, k)?;
        f = std::mem::replace(&mut g, r);
        let nb = dup_sub_mul(&a, &q, &b, k);
        a = std::mem::replace(&mut b, nb);
    }
    let a = dup_quo_ground(&a, &dup_lc(&f, k), k)?;
    Ok((a, dup_monic(&f, k)?))
}

/// `dup_gcdex(f, g, K)`: `(s, t, h)` with `s*f + t*g = h = gcd(f, g)`.
pub fn dup_gcdex(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Gcd<Vec<Coef>>> {
    let (s, h) = dup_half_gcdex(f, g, k)?;
    let ff = dup_sub_mul(&h, &s, f, k);
    let t = dup_quo(&ff, g, k)?;
    Ok((s, t, h))
}

/// `dup_invert(f, g, K)`: `f**-1 mod g`.
pub fn dup_invert(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    let (s, h) = dup_half_gcdex(f, g, k)?;
    if h == [k.one()] {
        dup_rem(&s, g, k)
    } else {
        Err(PolyError::NotInvertible)
    }
}

// -- remainder sequences and resultants -----------------------------------------------------

/// `dup_euclidean_prs(f, g, K)`.
pub fn dup_euclidean_prs(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Vec<Coef>>> {
    let mut prs = vec![f.to_vec(), g.to_vec()];
    let (mut f, mut g) = (f.to_vec(), g.to_vec());
    let mut h = dup_rem(&f, &g, k)?;
    while !h.is_empty() {
        prs.push(h.clone());
        f = std::mem::replace(&mut g, h);
        h = dup_rem(&f, &g, k)?;
    }
    Ok(prs)
}

/// `dup_primitive_prs(f, g, K)`.
pub fn dup_primitive_prs(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Vec<Coef>>> {
    let mut prs = vec![f.to_vec(), g.to_vec()];
    let (mut f, mut g) = (f.to_vec(), g.to_vec());
    let mut h = dup_primitive(&dup_prem(&f, &g, k)?, k)?.1;
    while !h.is_empty() {
        prs.push(h.clone());
        f = std::mem::replace(&mut g, h);
        h = dup_primitive(&dup_prem(&f, &g, k)?, k)?.1;
    }
    Ok(prs)
}

/// `dup_inner_subresultants(f, g, K)`: the subresultant PRS and the scalar
/// subdeterminants.
pub fn dup_inner_subresultants(
    f: &[Coef],
    g: &[Coef],
    k: &Dom,
) -> PResult<(Vec<Vec<Coef>>, Vec<Coef>)> {
    let (mut n, mut m) = (dup_degree(f), dup_degree(g));
    let (mut f, mut g) = (f.to_vec(), g.to_vec());
    if n < m {
        std::mem::swap(&mut f, &mut g);
        std::mem::swap(&mut n, &mut m);
    }
    if f.is_empty() {
        return Ok((vec![], vec![]));
    }
    if g.is_empty() {
        return Ok((vec![f], vec![k.one()]));
    }
    let mut r = vec![f.clone(), g.clone()];
    let mut d = (n - m) as usize;
    let b = k.pow(&k.neg(&k.one()), d + 1);
    let mut h = dup_mul_ground(&dup_prem(&f, &g, k)?, &b, k);
    let mut lc = dup_lc(&g, k);
    let mut c = k.pow(&lc, d);
    let mut s = vec![k.one(), c.clone()];
    c = k.neg(&c);
    while !h.is_empty() {
        let kk = dup_degree(&h);
        r.push(h.clone());
        f = std::mem::replace(&mut g, h);
        d = (m - kk) as usize;
        m = kk;
        let b = k.mul(&k.neg(&lc), &k.pow(&c, d));
        h = dup_quo_ground(&dup_prem(&f, &g, k)?, &b, k)?;
        lc = dup_lc(&g, k);
        c = if d > 1 {
            let q = k.pow(&c, d - 1);
            k.quo(&k.pow(&k.neg(&lc), d), &q)?
        } else {
            k.neg(&lc)
        };
        s.push(k.neg(&c));
    }
    Ok((r, s))
}

/// `dup_subresultants(f, g, K)`.
pub fn dup_subresultants(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Vec<Coef>>> {
    Ok(dup_inner_subresultants(f, g, k)?.0)
}

/// `dup_prs_resultant(f, g, K)`: the resultant and the PRS.
pub fn dup_prs_resultant(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<(Coef, Vec<Vec<Coef>>)> {
    if f.is_empty() || g.is_empty() {
        return Ok((k.zero(), vec![]));
    }
    let (r, s) = dup_inner_subresultants(f, g, k)?;
    if dup_degree(r.last().unwrap()) > 0 {
        return Ok((k.zero(), r));
    }
    let scalar = s.last().unwrap();
    // The PRS starts with the larger-degree argument. Restore the caller's
    // order for the scalar determinant, not for the PRS itself.
    let flip = resultant_swap_sign(dup_degree(f), dup_degree(g));
    Ok((if flip { k.neg(scalar) } else { scalar.clone() }, r))
}

fn resultant_swap_sign(m: i64, n: i64) -> bool {
    m < n && m % 2 == 1 && n % 2 == 1
}

/// `dup_resultant(f, g, K)`.
pub fn dup_resultant(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Coef> {
    if let Some(r) = modres::dup_zz_resultant(f, g, k)
        .or_else(|| modres::dup_resultant_univariate_ground(f, g, k))
    {
        return Ok(r);
    }
    if *k == Dom::QQ && f.len().min(g.len()) > 2 {
        // res(a*f, b*g) = a**m * b**n * res(f, g), without fractions on the way.
        let (a, f) = dup_clear_denoms(f, k, Some(&Dom::ZZ), true);
        let (b, g) = dup_clear_denoms(g, k, Some(&Dom::ZZ), true);
        let r = dup_resultant(&f, &g, &Dom::ZZ)?;
        let zz = Dom::ZZ;
        let scale = zz.mul(&zz.pow(&a, g.len() - 1), &zz.pow(&b, f.len() - 1));
        return k.quo(&k.convert_from(&r, &zz)?, &k.convert_from(&scale, &zz)?);
    }
    Ok(dup_prs_resultant(f, g, k)?.0)
}

/// `dmp_inner_subresultants(f, g, u, K)` for `u > 0`.
pub fn dmp_inner_subresultants(
    f: &Dmp,
    g: &Dmp,
    u: usize,
    k: &Dom,
) -> PResult<(Vec<Dmp>, Vec<Dmp>)> {
    if u == 0 {
        let (r, s) = dup_inner_subresultants(f.leaf(), g.leaf(), k)?;
        return Ok((
            r.into_iter().map(Dmp::L).collect(),
            s.into_iter().map(|c| dmp_ground(&c, 0)).collect(),
        ));
    }
    let (mut n, mut m) = (dmp_degree(f, u), dmp_degree(g, u));
    let (mut f, mut g) = (f.clone(), g.clone());
    if n < m {
        std::mem::swap(&mut f, &mut g);
        std::mem::swap(&mut n, &mut m);
    }
    if dmp_zero_p(&f, u) {
        return Ok((vec![], vec![]));
    }
    let v = u - 1;
    if dmp_zero_p(&g, u) {
        return Ok((vec![f], vec![dmp_ground(&k.one(), v)]));
    }
    let mut r = vec![f.clone(), g.clone()];
    let mut d = (n - m) as usize;
    let b = dmp_pow(&dmp_ground(&k.neg(&k.one()), v), d + 1, v, k);
    let mut h = dmp_mul_term(&dmp_prem(&f, &g, u, k)?, &b, 0, u, k);
    let mut lc = dmp_lc(&g, u);
    let mut c = dmp_pow(&lc, d, v, k);
    let mut s = vec![dmp_ground(&k.one(), v), c.clone()];
    c = dmp_neg(&c, v, k);
    while !dmp_zero_p(&h, u) {
        let kk = dmp_degree(&h, u);
        r.push(h.clone());
        f = std::mem::replace(&mut g, h);
        d = (m - kk) as usize;
        m = kk;
        let b = dmp_mul(&dmp_neg(&lc, v, k), &dmp_pow(&c, d, v, k), v, k);
        let p = dmp_prem(&f, &g, u, k)?;
        // SymPy divides each coefficient without stripping.
        h = Dmp::N(
            p.node()
                .iter()
                .map(|ch| dmp_quo(ch, &b, v, k))
                .collect::<PResult<_>>()?,
        );
        lc = dmp_lc(&g, u);
        c = if d > 1 {
            let p = dmp_pow(&dmp_neg(&lc, v, k), d, v, k);
            let q = dmp_pow(&c, d - 1, v, k);
            dmp_quo(&p, &q, v, k)?
        } else {
            dmp_neg(&lc, v, k)
        };
        s.push(dmp_neg(&c, v, k));
    }
    Ok((r, s))
}

/// `dmp_subresultants(f, g, u, K)`.
pub fn dmp_subresultants(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Vec<Dmp>> {
    Ok(dmp_inner_subresultants(f, g, u, k)?.0)
}

/// `dmp_prs_resultant(f, g, u, K)` for `u > 0`.
pub fn dmp_prs_resultant(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, Vec<Dmp>)> {
    if dmp_zero_p(f, u) || dmp_zero_p(g, u) {
        return Ok((dmp_zero(u - 1), vec![]));
    }
    let (r, s) = dmp_inner_subresultants(f, g, u, k)?;
    if dmp_degree(r.last().unwrap(), u) > 0 {
        return Ok((dmp_zero(u - 1), r));
    }
    let scalar = s.last().unwrap();
    let flip = resultant_swap_sign(dmp_degree(f, u), dmp_degree(g, u));
    Ok((
        if flip {
            dmp_neg(scalar, u - 1, k)
        } else {
            scalar.clone()
        },
        r,
    ))
}

/// `dmp_resultant(f, g, u, K)` for `u > 0`.
pub fn dmp_resultant(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if let Some(r) = modres_multi::resultant(f, g, u, k)? {
        return Ok(r);
    }
    Ok(dmp_prs_resultant(f, g, u, k)?.0)
}

fn disc_sign(d: i64) -> i64 {
    if ((d * (d - 1)) / 2) % 2 == 0 { 1 } else { -1 }
}

/// `dup_discriminant(f, K)`.
pub fn dup_discriminant(f: &[Coef], k: &Dom) -> PResult<Coef> {
    let d = dup_degree(f);
    if d <= 0 {
        return Ok(k.zero());
    }
    let c = dup_lc(f, k);
    let r = dup_resultant(f, &dup_diff(f, 1, k), k)?;
    k.quo(&r, &k.mul(&c, &k.from_int(disc_sign(d))))
}

/// `dmp_discriminant(f, u, K)` for `u > 0`.
pub fn dmp_discriminant(f: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    let (d, v) = (dmp_degree(f, u), u - 1);
    if d <= 0 {
        return Ok(dmp_zero(v));
    }
    let c = dmp_lc(f, u);
    let r = dmp_resultant(f, &dmp_diff(f, 1, u, k), u, k)?;
    let c = dmp_mul_ground(&c, &k.from_int(disc_sign(d)), v, k);
    dmp_quo(&r, &c, v, k)
}

// -- trivial cases --------------------------------------------------------------------

fn dup_rr_trivial_gcd(f: &[Coef], g: &[Coef], k: &Dom) -> Option<Gcd<Vec<Coef>>> {
    let (one, mone) = (k.one(), k.neg(&k.one()));
    match (f.is_empty(), g.is_empty()) {
        (true, true) => Some((vec![], vec![], vec![])),
        (true, false) => Some(if k.is_nonnegative(&dup_lc(g, k)) {
            (g.to_vec(), vec![], vec![one])
        } else {
            (dup_neg(g, k), vec![], vec![mone])
        }),
        (false, true) => Some(if k.is_nonnegative(&dup_lc(f, k)) {
            (f.to_vec(), vec![one], vec![])
        } else {
            (dup_neg(f, k), vec![mone], vec![])
        }),
        (false, false) => None,
    }
}

fn dup_ff_trivial_gcd(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Option<Gcd<Vec<Coef>>>> {
    Ok(match (f.is_empty(), g.is_empty()) {
        (true, true) => Some((vec![], vec![], vec![])),
        (true, false) => Some((dup_monic(g, k)?, vec![], vec![dup_lc(g, k)])),
        (false, true) => Some((dup_monic(f, k)?, vec![dup_lc(f, k)], vec![])),
        (false, false) => None,
    })
}

fn dmp_rr_trivial_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Option<Gcd<Dmp>>> {
    let (zero_f, zero_g) = (dmp_zero_p(f, u), dmp_zero_p(g, u));
    let mone = k.neg(&k.one());
    Ok(if zero_f && zero_g {
        Some((dmp_zero(u), dmp_zero(u), dmp_zero(u)))
    } else if zero_f {
        Some(if k.is_nonnegative(&dmp_ground_lc(g, u, k)) {
            (g.clone(), dmp_zero(u), dmp_one(u, k))
        } else {
            (dmp_neg(g, u, k), dmp_zero(u), dmp_ground(&mone, u))
        })
    } else if zero_g {
        Some(if k.is_nonnegative(&dmp_ground_lc(f, u, k)) {
            (f.clone(), dmp_one(u, k), dmp_zero(u))
        } else {
            (dmp_neg(f, u, k), dmp_ground(&mone, u), dmp_zero(u))
        })
    } else if dmp_one_p(f, u, k) || dmp_one_p(g, u, k) {
        Some((dmp_one(u, k), f.clone(), g.clone()))
    } else {
        dmp_simplify_gcd(f, g, u, k)?
    })
}

fn dmp_ff_trivial_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Option<Gcd<Dmp>>> {
    let (zero_f, zero_g) = (dmp_zero_p(f, u), dmp_zero_p(g, u));
    Ok(if zero_f && zero_g {
        Some((dmp_zero(u), dmp_zero(u), dmp_zero(u)))
    } else if zero_f {
        Some((
            dmp_ground_monic(g, u, k)?,
            dmp_zero(u),
            dmp_ground(&dmp_ground_lc(g, u, k), u),
        ))
    } else if zero_g {
        Some((
            dmp_ground_monic(f, u, k)?,
            dmp_ground(&dmp_ground_lc(f, u, k), u),
            dmp_zero(u),
        ))
    } else {
        dmp_simplify_gcd(f, g, u, k)?
    })
}

fn dmp_simplify_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Option<Gcd<Dmp>>> {
    let (df, dg) = (dmp_degree(f, u), dmp_degree(g, u));
    if df > 0 && dg > 0 {
        return Ok(None);
    }
    let (ff, gg) = if df == 0 && dg == 0 {
        (dmp_lc(f, u), dmp_lc(g, u))
    } else if df == 0 {
        (dmp_lc(f, u), dmp_content(g, u, k)?)
    } else {
        (dmp_content(f, u, k)?, dmp_lc(g, u))
    };
    let v = u - 1;
    let h = dmp_gcd(&ff, &gg, v, k)?;
    let quo_all = |p: &Dmp| -> PResult<Dmp> {
        Ok(Dmp::N(
            p.node()
                .iter()
                .map(|c| dmp_quo(c, &h, v, k))
                .collect::<PResult<_>>()?,
        ))
    };
    let (cff, cfg) = (quo_all(f)?, quo_all(g)?);
    Ok(Some((Dmp::N(vec![h]), cff, cfg)))
}

// -- PRS gcds -------------------------------------------------------------------------

/// `dup_rr_prs_gcd(f, g, K)`: gcd over a ring by subresultants.
pub fn dup_rr_prs_gcd(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Gcd<Vec<Coef>>> {
    if let Some(r) = dup_rr_trivial_gcd(f, g, k) {
        return Ok(r);
    }
    let (fc, ff) = dup_primitive(f, k)?;
    let (gc, gg) = dup_primitive(g, k)?;
    let c = k.gcd(&fc, &gc);
    let h = dup_subresultants(&ff, &gg, k)?.pop().unwrap();
    let (_, h) = dup_primitive(&h, k)?;
    let c = k.mul(&c, &k.canonical_unit(&dup_lc(&h, k)));
    let h = dup_mul_ground(&h, &c, k);
    let (cff, cfg) = (dup_quo(f, &h, k)?, dup_quo(g, &h, k)?);
    Ok((h, cff, cfg))
}

/// `dup_ff_prs_gcd(f, g, K)`: gcd over a field by subresultants.
pub fn dup_ff_prs_gcd(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Gcd<Vec<Coef>>> {
    if let Some(r) = dup_ff_trivial_gcd(f, g, k)? {
        return Ok(r);
    }
    let h = dup_subresultants(f, g, k)?.pop().unwrap();
    let h = dup_monic(&h, k)?;
    let (cff, cfg) = (dup_quo(f, &h, k)?, dup_quo(g, &h, k)?);
    Ok((h, cff, cfg))
}

fn leaf3((a, b, c): Gcd<Vec<Coef>>) -> Gcd<Dmp> {
    (Dmp::L(a), Dmp::L(b), Dmp::L(c))
}

/// `dmp_rr_prs_gcd(f, g, u, K)`.
pub fn dmp_rr_prs_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Gcd<Dmp>> {
    if u == 0 {
        return dup_rr_prs_gcd(f.leaf(), g.leaf(), k).map(leaf3);
    }
    if let Some(r) = dmp_rr_trivial_gcd(f, g, u, k)? {
        return Ok(r);
    }
    let (fc, ff) = dmp_primitive(f, u, k)?;
    let (gc, gg) = dmp_primitive(g, u, k)?;
    let h = dmp_subresultants(&ff, &gg, u, k)?.pop().unwrap();
    let (c, _, _) = dmp_rr_prs_gcd(&fc, &gc, u - 1, k)?;
    let (_, h) = dmp_primitive(&h, u, k)?;
    let mut h = dmp_mul_term(&h, &c, 0, u, k);
    let unit = k.canonical_unit(&dmp_ground_lc(&h, u, k));
    if unit != k.one() {
        h = dmp_mul_ground(&h, &unit, u, k);
    }
    let (cff, cfg) = (dmp_quo(f, &h, u, k)?, dmp_quo(g, &h, u, k)?);
    Ok((h, cff, cfg))
}

/// `dmp_ff_prs_gcd(f, g, u, K)`.
pub fn dmp_ff_prs_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Gcd<Dmp>> {
    if u == 0 {
        return dup_ff_prs_gcd(f.leaf(), g.leaf(), k).map(leaf3);
    }
    if let Some(r) = dmp_ff_trivial_gcd(f, g, u, k)? {
        return Ok(r);
    }
    let (fc, ff) = dmp_primitive(f, u, k)?;
    let (gc, gg) = dmp_primitive(g, u, k)?;
    let h = dmp_subresultants(&ff, &gg, u, k)?.pop().unwrap();
    let (c, _, _) = dmp_ff_prs_gcd(&fc, &gc, u - 1, k)?;
    let (_, h) = dmp_primitive(&h, u, k)?;
    let h = dmp_mul_term(&h, &c, 0, u, k);
    let h = dmp_ground_monic(&h, u, k)?;
    let (cff, cfg) = (dmp_quo(f, &h, u, k)?, dmp_quo(g, &h, u, k)?);
    Ok((h, cff, cfg))
}

// -- heuristic gcds ---------------------------------------------------------------------

const HEU_GCD_MAX: usize = 6;

fn int(c: &Coef) -> &BigInt {
    c.as_int()
}

fn dup_zz_gcd_interpolate(h: &BigInt, x: &BigInt) -> Vec<Coef> {
    let mut f = vec![];
    let mut h = h.clone();
    let half = x.div_floor(&BigInt::from(2));
    while !num_traits::Zero::is_zero(&h) {
        crate::domain::arith::before_long(h.bits());
        let mut g = h.mod_floor(x);
        if g > half {
            g -= x;
        }
        h = (&h - &g).div_floor(x);
        f.insert(0, Coef::Int(g));
    }
    f
}

/// The evaluation point of the heuristic gcd, from the norms and leading
/// coefficients.
fn heu_start(f_norm: &BigInt, g_norm: &BigInt, f_lc: &BigInt, g_lc: &BigInt) -> BigInt {
    let b: BigInt = 2 * f_norm.min(g_norm) + 29;
    let a = b.clone().min(99 * b.sqrt());
    let c = 2 * f_norm
        .div_floor(&f_lc.abs())
        .min(g_norm.div_floor(&g_lc.abs()))
        + 4;
    a.max(c)
}

fn heu_next(x: &BigInt) -> BigInt {
    let p: BigInt = 73794 * x * x.sqrt().sqrt();
    p.div_floor(&BigInt::from(27011))
}

/// `dup_zz_heu_gcd(f, g, K)`: heuristic gcd over `ZZ`.
pub fn dup_zz_heu_gcd(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Gcd<Vec<Coef>>> {
    if let Some(r) = dup_rr_trivial_gcd(f, g, k) {
        return Ok(r);
    }
    let (df, dg) = (dup_degree(f), dup_degree(g));
    let (gcd, f, g) = dup_extract(f, g, k)?;
    if df == 0 || dg == 0 {
        return Ok((vec![gcd], f, g));
    }
    let (f_norm, g_norm) = (dup_max_norm(&f, k), dup_max_norm(&g, k));
    let mut x = heu_start(
        int(&f_norm),
        int(&g_norm),
        int(&dup_lc(&f, k)),
        int(&dup_lc(&g, k)),
    );
    for _ in 0..HEU_GCD_MAX {
        let xc = Coef::Int(x.clone());
        let (ff, gg) = (dup_eval(&f, &xc, k), dup_eval(&g, &xc, k));
        if !ff.is_zero() && !gg.is_zero() {
            let (ff, gg) = (int(&ff), int(&gg));
            let hh = igcd(ff, gg);
            let (cff, cfg) = (ff.div_floor(&hh), gg.div_floor(&hh));
            let h = dup_primitive(&dup_zz_gcd_interpolate(&hh, &x), k)?.1;
            let (cff_, r) = dup_div(&f, &h, k)?;
            if r.is_empty() {
                let (cfg_, r) = dup_div(&g, &h, k)?;
                if r.is_empty() {
                    return Ok((dup_mul_ground(&h, &gcd, k), cff_, cfg_));
                }
            }
            let cff = dup_zz_gcd_interpolate(&cff, &x);
            let (h, r) = dup_div(&f, &cff, k)?;
            if r.is_empty() {
                let (cfg_, r) = dup_div(&g, &h, k)?;
                if r.is_empty() {
                    return Ok((dup_mul_ground(&h, &gcd, k), cff, cfg_));
                }
            }
            let cfg = dup_zz_gcd_interpolate(&cfg, &x);
            let (h, r) = dup_div(&g, &cfg, k)?;
            if r.is_empty() {
                let (cff_, r) = dup_div(&f, &h, k)?;
                if r.is_empty() {
                    return Ok((dup_mul_ground(&h, &gcd, k), cff_, cfg));
                }
            }
        }
        x = heu_next(&x);
    }
    Err(PolyError::HeuristicGCDFailed)
}

fn dmp_zz_gcd_interpolate(h: &Dmp, x: &Coef, v: usize, k: &Dom) -> PResult<Dmp> {
    let mut f = vec![];
    let mut h = h.clone();
    while !dmp_zero_p(&h, v) {
        bela_par::work::leave_sometimes();
        let g = dmp_ground_trunc(&h, x, v, k)?;
        h = dmp_sub(&h, &g, v, k);
        h = dmp_quo_ground(&h, x, v, k)?;
        f.insert(0, g);
    }
    let f = Dmp::N(f);
    if k.is_negative(&dmp_ground_lc(&f, v + 1, k)) {
        Ok(dmp_neg(&f, v + 1, k))
    } else {
        Ok(f)
    }
}

/// `dmp_zz_heu_gcd(f, g, u, K)`: heuristic gcd over `ZZ[X]`.
pub fn dmp_zz_heu_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Gcd<Dmp>> {
    if u == 0 {
        return dup_zz_heu_gcd(f.leaf(), g.leaf(), k).map(leaf3);
    }
    if let Some(r) = dmp_rr_trivial_gcd(f, g, u, k)? {
        return Ok(r);
    }
    let (gcd, f, g) = dmp_ground_extract(f, g, u, k)?;
    if dense_zz_coprime(&f, &g, u) {
        // What the evaluation loop returns once it finds the gcd 1.
        return Ok((dmp_ground(&gcd, u), f, g));
    }
    let (f_norm, g_norm) = (dmp_max_norm(&f, u, k), dmp_max_norm(&g, u, k));
    let (f_lc, g_lc) = (dmp_ground_lc(&f, u, k), dmp_ground_lc(&g, u, k));
    let mut x = heu_start(int(&f_norm), int(&g_norm), int(&f_lc), int(&g_lc));
    let v = u - 1;
    for _ in 0..HEU_GCD_MAX {
        let xc = Coef::Int(x.clone());
        let (ff, gg) = (dmp_eval(&f, &xc, u, k), dmp_eval(&g, &xc, u, k));
        if !(dmp_zero_p(&ff, v) || dmp_zero_p(&gg, v)) {
            let (h, cff, cfg) = dmp_zz_heu_gcd(&ff, &gg, v, k)?;
            let h = dmp_zz_gcd_interpolate(&h, &xc, v, k)?;
            let h = dmp_ground_primitive(&h, u, k)?.1;
            let (cff_, r) = dmp_div(&f, &h, u, k)?;
            if dmp_zero_p(&r, u) {
                let (cfg_, r) = dmp_div(&g, &h, u, k)?;
                if dmp_zero_p(&r, u) {
                    return Ok((dmp_mul_ground(&h, &gcd, u, k), cff_, cfg_));
                }
            }
            let cff = dmp_zz_gcd_interpolate(&cff, &xc, v, k)?;
            let (h, r) = dmp_div(&f, &cff, u, k)?;
            if dmp_zero_p(&r, u) {
                let (cfg_, r) = dmp_div(&g, &h, u, k)?;
                if dmp_zero_p(&r, u) {
                    return Ok((dmp_mul_ground(&h, &gcd, u, k), cff, cfg_));
                }
            }
            let cfg = dmp_zz_gcd_interpolate(&cfg, &xc, v, k)?;
            let (h, r) = dmp_div(&g, &cfg, u, k)?;
            if dmp_zero_p(&r, u) {
                let (cff_, r) = dmp_div(&f, &h, u, k)?;
                if dmp_zero_p(&r, u) {
                    return Ok((dmp_mul_ground(&h, &gcd, u, k), cff_, cfg));
                }
            }
        }
        x = heu_next(&x);
    }
    Err(PolyError::HeuristicGCDFailed)
}

fn to_qq(c: &Coef) -> Coef {
    Dom::QQ
        .convert_from(c, &Dom::ZZ)
        .expect("ZZ converts to QQ")
}

/// `dup_qq_heu_gcd(f, g, K0)`: heuristic gcd over `QQ`.
pub fn dup_qq_heu_gcd(f: &[Coef], g: &[Coef], k0: &Dom) -> PResult<Gcd<Vec<Coef>>> {
    if let Some(r) = dup_ff_trivial_gcd(f, g, k0)? {
        return Ok(r);
    }
    let k1 = &k0.get_ring();
    let (cf, f) = dup_clear_denoms(f, k0, Some(k1), true);
    let (cg, g) = dup_clear_denoms(g, k0, Some(k1), true);
    let (h, cff, cfg) = integer_backend::gcd(
        IntegerPoly::Uni(&f),
        IntegerPoly::Uni(&g),
        GcdMode::HeuristicCofactors,
    )?;
    let (h, cff, cfg) = (h.into_leaf(), cff.into_leaf(), cfg.into_leaf());
    let h = dup_convert(&h, k1, k0);
    let c = dup_lc(&h, k0);
    let h = dup_monic(&h, k0)?;
    let cff = dup_mul_ground(&dup_convert(&cff, k1, k0), &k0.quo(&c, &to_qq(&cf))?, k0);
    let cfg = dup_mul_ground(&dup_convert(&cfg, k1, k0), &k0.quo(&c, &to_qq(&cg))?, k0);
    Ok((h, cff, cfg))
}

/// Whether `f` and `g` over `ZZ` provably have no common factor of
/// positive degree, by the modular certificate of the sparse heuristic gcd.
/// With many variables the heuristic gcd evaluates at integers of
/// thousands of digits; a coprime pair (a square-free test, most
/// cancellations) is settled here from word-sized images instead.
fn dense_zz_coprime(f: &Dmp, g: &Dmp, u: usize) -> bool {
    use crate::rings::{Gen, PolyRing, SPoly};
    let ring = PolyRing::new(
        (0..=u).map(|i| Gen::named(&format!("x{i}"))).collect(),
        Dom::ZZ,
    );
    crate::rings::zz_coprime(&SPoly::from_dense(&ring, f), &SPoly::from_dense(&ring, g))
}

/// `dmp_qq_heu_gcd(f, g, u, K0)`: heuristic gcd over `QQ[X]`.
pub fn dmp_qq_heu_gcd(f: &Dmp, g: &Dmp, u: usize, k0: &Dom) -> PResult<Gcd<Dmp>> {
    if u == 0 {
        return dup_qq_heu_gcd(f.leaf(), g.leaf(), k0).map(leaf3);
    }
    if let Some(r) = dmp_ff_trivial_gcd(f, g, u, k0)? {
        return Ok(r);
    }
    let k1 = &k0.get_ring();
    let (cf, f) = dmp_clear_denoms(f, u, k0, Some(k1), true);
    let (cg, g) = dmp_clear_denoms(g, u, k0, Some(k1), true);
    let (h, cff, cfg) = integer_backend::gcd(
        IntegerPoly::Multi(&f, u),
        IntegerPoly::Multi(&g, u),
        GcdMode::HeuristicCofactors,
    )?;
    let h = dmp_convert(&h, u, k1, k0);
    let c = dmp_ground_lc(&h, u, k0);
    let h = dmp_ground_monic(&h, u, k0)?;
    let cff = dmp_mul_ground(
        &dmp_convert(&cff, u, k1, k0),
        &k0.quo(&c, &to_qq(&cf))?,
        u,
        k0,
    );
    let cfg = dmp_mul_ground(
        &dmp_convert(&cfg, u, k1, k0),
        &k0.quo(&c, &to_qq(&cg))?,
        u,
        k0,
    );
    Ok((h, cff, cfg))
}

// -- gcd, lcm, content, cancel --------------------------------------------------------------

/// `dup_inner_gcd(f, g, K)`: `(h, cff, cfg)` with `h = gcd(f, g)`.
pub fn dup_inner_gcd(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Gcd<Vec<Coef>>> {
    // SymPy checks `K.is_RR or K.is_CC` here, not `K.is_Exact` as
    // `_dmp_inner_gcd` does, so `RR[z]` keeps its inexact coefficients.
    if k.is_float() {
        // Through the exact domain (QQ or QQ_I) and back.
        let exact = k.get_exact();
        let f = crate::densebasic::dup_try_convert(f, k, &exact)?;
        let g = crate::densebasic::dup_try_convert(g, k, &exact)?;
        let (h, cff, cfg) = dup_inner_gcd(&f, &g, &exact)?;
        let back = |p: &[Coef]| crate::densebasic::dup_try_convert(p, &exact, k);
        return Ok((back(&h)?, back(&cff)?, back(&cfg)?));
    }
    if k.is_field() {
        if *k == Dom::QQ_I {
            if gaussian::coprime(&Dmp::L(f.to_vec()), &Dmp::L(g.to_vec()), 0) {
                return Ok((vec![k.one()], f.to_vec(), g.to_vec()));
            }
            if let Some(r) = dup_ff_trivial_gcd(f, g, k)? {
                return Ok(r);
            }
            let (h, cff, cfg) =
                gaussian::qq_i_prs_gcd(&Dmp::L(f.to_vec()), &Dmp::L(g.to_vec()), 0)?;
            return Ok((h.into_leaf(), cff.into_leaf(), cfg.into_leaf()));
        }
        if *k == Dom::QQ {
            match dup_qq_heu_gcd(f, g, k) {
                Err(PolyError::HeuristicGCDFailed) => {}
                r => return r,
            }
        }
        // The remainders of short polynomials have no time to grow.
        if matches!(k, Dom::Alg(_)) && f.len().min(g.len()) > 3 {
            let (a, b) = (Dmp::L(f.to_vec()), Dmp::L(g.to_vec()));
            if let Some((h, a, b)) = number_field::cofactors(&a, &b, 0, k)? {
                return Ok((h.into_leaf(), a.into_leaf(), b.into_leaf()));
            }
        }
        // For larger number fields the subresultant coefficients swell.
        // Keep small inputs on PRS; the modular function-field algorithm
        // reconstructs and trial-divides before accepting a monic gcd.
        if let Dom::Alg(field) = k
            && field.degree() >= 8
            && f.len().min(g.len()) >= 9
        {
            use crate::rings::{Gen, PolyRing, SPoly};
            let ring = PolyRing::new(vec![Gen::named("_gcd_x")], k.clone());
            let a = SPoly::from_dense(&ring, &Dmp::L(f.to_vec()));
            let b = SPoly::from_dense(&ring, &Dmp::L(g.to_vec()));
            let (h, a, b) = crate::modulargcd::func_field_modgcd(&a, &b)?;
            return Ok((
                h.to_dense().into_leaf(),
                a.to_dense().into_leaf(),
                b.to_dense().into_leaf(),
            ));
        }
        if let Some(r) = fraction_field::cofactors(f, g, k)? {
            return Ok(r);
        }
        dup_ff_prs_gcd(f, g, k)
    } else if *k == Dom::ZZ {
        let (h, a, b) =
            integer_backend::gcd(IntegerPoly::Uni(f), IntegerPoly::Uni(g), GcdMode::Cofactors)?;
        Ok((h.into_leaf(), a.into_leaf(), b.into_leaf()))
    } else {
        dup_rr_prs_gcd(f, g, k)
    }
}

pub(crate) fn dup_zz_cofactors_rust(
    f: &[Coef],
    g: &[Coef],
    heuristic: bool,
) -> PResult<Gcd<Vec<Coef>>> {
    if !heuristic && let Some(result) = modgcd_zz::cofactors(f, g) {
        return Ok(result);
    }
    match dup_zz_heu_gcd(f, g, &Dom::ZZ) {
        Err(PolyError::HeuristicGCDFailed) if !heuristic => dup_rr_prs_gcd(f, g, &Dom::ZZ),
        r => r,
    }
}

pub(crate) fn dmp_zz_cofactors_rust(
    f: &Dmp,
    g: &Dmp,
    u: usize,
    heuristic: bool,
) -> PResult<Gcd<Dmp>> {
    if heuristic {
        dmp_zz_heu_gcd(f, g, u, &Dom::ZZ)
    } else {
        dmp_inner_gcd_rust(f, g, u, &Dom::ZZ)
    }
}

fn dmp_inner_gcd_raw(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Gcd<Dmp>> {
    if u >= 2 && matches!(k, Dom::ZZ | Dom::QQ) {
        use crate::rings::{Gen, PolyRing, SPoly};
        let ring = PolyRing::new(
            (0..=u).map(|i| Gen::named(&format!("x{i}"))).collect(),
            k.clone(),
        );
        let a = SPoly::from_dense(&ring, f);
        let b = SPoly::from_dense(&ring, g);
        if let Some((h, a, b)) = a.sparse_cofactor_gcd(&b)? {
            return Ok((h.to_dense(), a.to_dense(), b.to_dense()));
        }
    }
    if !k.is_exact() {
        let exact = k.get_exact();
        let f = crate::densebasic::dmp_try_convert(f, u, k, &exact)?;
        let g = crate::densebasic::dmp_try_convert(g, u, k, &exact)?;
        let (h, cff, cfg) = dmp_inner_gcd_raw(&f, &g, u, &exact)?;
        let back = |p: &Dmp| crate::densebasic::dmp_try_convert(p, u, &exact, k);
        return Ok((back(&h)?, back(&cff)?, back(&cfg)?));
    }
    if k.is_field() {
        if *k == Dom::QQ_I {
            if gaussian::coprime(f, g, u) {
                return Ok((dmp_one(u, k), f.clone(), g.clone()));
            }
            if let Some(r) = dmp_ff_trivial_gcd(f, g, u, k)? {
                return Ok(r);
            }
            return gaussian::qq_i_prs_gcd(f, g, u);
        }
        if *k == Dom::QQ {
            match dmp_qq_heu_gcd(f, g, u, k) {
                Err(PolyError::HeuristicGCDFailed) => {}
                r => return r,
            }
        }
        if matches!(k, Dom::Alg(_)) {
            if let Some(r) = dmp_ff_trivial_gcd(f, g, u, k)? {
                return Ok(r);
            }
            if let Some(r) = number_field::cofactors(f, g, u, k)? {
                return Ok(r);
            }
        }
        dmp_ff_prs_gcd(f, g, u, k)
    } else {
        if *k == Dom::ZZ {
            match dmp_zz_heu_gcd(f, g, u, k) {
                Err(PolyError::HeuristicGCDFailed) => {}
                r => return r,
            }
        }
        dmp_rr_prs_gcd(f, g, u, k)
    }
}

/// `dmp_inner_gcd(f, g, u, K)`.
pub fn dmp_inner_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Gcd<Dmp>> {
    if u == 0 {
        return dup_inner_gcd(f.leaf(), g.leaf(), k).map(leaf3);
    }
    if *k == Dom::ZZ {
        return integer_backend::gcd(
            IntegerPoly::Multi(f, u),
            IntegerPoly::Multi(g, u),
            GcdMode::Cofactors,
        );
    }
    if *k == Dom::QQ && integer_backend::external_backend_selected() {
        match dmp_qq_heu_gcd(f, g, u, k) {
            Err(PolyError::HeuristicGCDFailed) => {}
            result => return result,
        }
    }
    dmp_inner_gcd_rust(f, g, u, k)
}

fn dmp_inner_gcd_rust(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Gcd<Dmp>> {
    let (j, fg) = dmp_multi_deflate(&[f.clone(), g.clone()], u, k);
    let (h, cff, cfg) = dmp_inner_gcd_raw(&fg[0], &fg[1], u, k)?;
    Ok((
        dmp_inflate(&h, &j, u, k),
        dmp_inflate(&cff, &j, u, k),
        dmp_inflate(&cfg, &j, u, k),
    ))
}

/// `dup_gcd(f, g, K)` and `dmp_gcd(f, g, u, K)`.
pub fn dup_gcd(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    if *k == Dom::ZZ {
        return Ok(integer_backend::gcd(
            IntegerPoly::Uni(f),
            IntegerPoly::Uni(g),
            GcdMode::OnlyGcd,
        )?
        .0
        .into_leaf());
    }
    if *k == Dom::QQ && integer_backend::external_backend_selected() {
        let (_, a) = dup_clear_denoms(f, k, Some(&Dom::ZZ), true);
        let (_, b) = dup_clear_denoms(g, k, Some(&Dom::ZZ), true);
        let h = dup_gcd(&a, &b, &Dom::ZZ)?;
        return dup_monic(&dup_convert(&h, &Dom::ZZ, k), k);
    }
    Ok(dup_inner_gcd(f, g, k)?.0)
}

pub fn dmp_gcd(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_gcd(f.leaf(), g.leaf(), k)?));
    }
    if *k == Dom::ZZ {
        return Ok(integer_backend::gcd(
            IntegerPoly::Multi(f, u),
            IntegerPoly::Multi(g, u),
            GcdMode::OnlyGcd,
        )?
        .0);
    }
    if *k == Dom::QQ && integer_backend::external_backend_selected() {
        let (_, a) = dmp_clear_denoms(f, u, k, Some(&Dom::ZZ), true);
        let (_, b) = dmp_clear_denoms(g, u, k, Some(&Dom::ZZ), true);
        let h = dmp_gcd(&a, &b, u, &Dom::ZZ)?;
        return dmp_ground_monic(&dmp_convert(&h, u, &Dom::ZZ, k), u, k);
    }
    dmp_gcd_rust(f, g, u, k)
}

/// The gcd part of [`dmp_inner_gcd_rust`]: the same deflation and gcd,
/// but only the gcd is inflated back, and inputs that cannot be deflated
/// are not copied. A content computation takes the gcd of a small running
/// content with each coefficient; inflating and copying the coefficient's
/// cofactor dominated it for sparse polynomials of large degree.
pub(crate) fn dmp_gcd_rust(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    let mut b = vec![0usize; u + 1];
    deflation_exponents(f, 0, &mut b);
    deflation_exponents(g, 0, &mut b);
    if b.iter().all(|&e| e <= 1) {
        return Ok(dmp_inner_gcd_raw(f, g, u, k)?.0);
    }
    let (j, fg) = dmp_multi_deflate(&[f.clone(), g.clone()], u, k);
    let h = dmp_inner_gcd_raw(&fg[0], &fg[1], u, k)?.0;
    Ok(dmp_inflate(&h, &j, u, k))
}

/// The gcd of the exponents of each variable over the nonzero terms of
/// `f`, folded into `b` (zero where a variable never occurs), as
/// `dmp_multi_deflate` computes them, without building the term list.
fn deflation_exponents(f: &Dmp, level: usize, b: &mut [usize]) {
    match f {
        Dmp::L(cs) => {
            let n = cs.len();
            for (i, c) in cs.iter().enumerate() {
                if !c.is_zero() {
                    b[level] = b[level].gcd(&(n - 1 - i));
                }
            }
        }
        Dmp::N(ps) => {
            let n = ps.len();
            for (i, p) in ps.iter().enumerate() {
                if !dmp_zero_p(p, b.len() - level - 2) {
                    b[level] = b[level].gcd(&(n - 1 - i));
                    deflation_exponents(p, level + 1, b);
                }
            }
        }
    }
}

/// `dup_lcm(f, g, K)`.
pub fn dup_lcm(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    if k.is_field() {
        dup_ff_lcm(f, g, k)
    } else {
        dup_rr_lcm(f, g, k)
    }
}

pub fn dup_ff_lcm(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    if f.is_empty() || g.is_empty() {
        return Ok(vec![]);
    }
    let h = dup_quo(&dup_mul(f, g, k), &dup_gcd(f, g, k)?, k)?;
    dup_monic(&h, k)
}

pub fn dup_rr_lcm(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    if f.is_empty() || g.is_empty() {
        return Ok(vec![]);
    }
    let (fc, f) = dup_primitive(f, k)?;
    let (gc, g) = dup_primitive(g, k)?;
    let c = k.try_lcm(&fc, &gc)?;
    let h = dup_quo(&dup_mul(&f, &g, k), &dup_gcd(&f, &g, k)?, k)?;
    let unit = k.canonical_unit(&dup_lc(&h, k));
    Ok(dup_mul_ground(&h, &k.mul(&c, &unit), k))
}

/// `dmp_lcm(f, g, u, K)`.
pub fn dmp_lcm(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if k.is_field() {
        dmp_ff_lcm(f, g, u, k)
    } else {
        dmp_rr_lcm(f, g, u, k)
    }
}

pub fn dmp_ff_lcm(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if dmp_zero_p(f, u) || dmp_zero_p(g, u) {
        return Ok(dmp_zero(u));
    }
    if u == 0 {
        return Ok(Dmp::L(dup_ff_lcm(f.leaf(), g.leaf(), k)?));
    }
    let h = dmp_quo(&dmp_mul(f, g, u, k), &dmp_gcd(f, g, u, k)?, u, k)?;
    dmp_ground_monic(&h, u, k)
}

pub fn dmp_rr_lcm(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if dmp_zero_p(f, u) || dmp_zero_p(g, u) {
        return Ok(dmp_zero(u));
    }
    if u == 0 {
        return Ok(Dmp::L(dup_rr_lcm(f.leaf(), g.leaf(), k)?));
    }
    let (fc, f) = dmp_ground_primitive(f, u, k)?;
    let (gc, g) = dmp_ground_primitive(g, u, k)?;
    let c = k.try_lcm(&fc, &gc)?;
    let h = dmp_quo(&dmp_mul(&f, &g, u, k), &dmp_gcd(&f, &g, u, k)?, u, k)?;
    Ok(dmp_mul_ground(&h, &c, u, k))
}

/// `dmp_content(f, u, K)` for `u > 0`: the gcd of the coefficients in
/// `K[X']`.
pub fn dmp_content(f: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    let (mut cont, v) = (dmp_lc(f, u), u - 1);
    if dmp_zero_p(f, u) {
        return Ok(cont);
    }
    for c in f.node().iter().skip(1) {
        cont = dmp_gcd(&cont, c, v, k)?;
        if dmp_one_p(&cont, v, k) {
            break;
        }
    }
    if k.is_negative(&dmp_ground_lc(&cont, v, k)) {
        Ok(dmp_neg(&cont, v, k))
    } else {
        Ok(cont)
    }
}

/// `dmp_primitive(f, u, K)` for `u > 0`: the content and primitive part.
pub fn dmp_primitive(f: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, Dmp)> {
    let (cont, v) = (dmp_content(f, u, k)?, u - 1);
    if dmp_zero_p(f, u) || dmp_one_p(&cont, v, k) {
        return Ok((cont, f.clone()));
    }
    let p = f
        .node()
        .iter()
        .map(|c| dmp_quo(c, &cont, v, k))
        .collect::<PResult<_>>()?;
    Ok((cont, Dmp::N(p)))
}

/// `dmp_cancel(f, g, u, K, include=False)`: `(cp, cq, p, q)` with
/// `f/g = (cp/cq)*(p/q)`; `cp` and `cq` are in `ZZ`.
pub fn dmp_cancel_parts(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Coef, Coef, Dmp, Dmp)> {
    let (ring, cq, cp, f, g) = if k.is_field() && k.has_assoc_ring() {
        let ring = k.get_ring();
        let (cq, f) = dmp_clear_denoms(f, u, k, Some(&ring), true);
        let (cp, g) = dmp_clear_denoms(g, u, k, Some(&ring), true);
        (ring, cq, cp, f, g)
    } else {
        (k.clone(), k.one(), k.one(), f.clone(), g.clone())
    };
    let ring = &ring;
    let (_, mut p, mut q) = dmp_inner_gcd(&f, &g, u, ring)?;
    let (mut cp, cq) = if ring != k {
        let h = ring.gcd(&cp, &cq);
        let (cp, cq) = (ring.quo(&cp, &h)?, ring.quo(&cq, &h)?);
        p = dmp_convert(&p, u, ring, k);
        q = dmp_convert(&q, u, ring, k);
        (cp, cq)
    } else {
        (cp, cq)
    };
    let p_neg = k.is_negative(&dmp_ground_lc(&p, u, k));
    let q_neg = k.is_negative(&dmp_ground_lc(&q, u, k));
    if p_neg && q_neg {
        p = dmp_neg(&p, u, k);
        q = dmp_neg(&q, u, k);
    } else if p_neg {
        cp = ring.neg(&cp);
        p = dmp_neg(&p, u, k);
    } else if q_neg {
        cp = ring.neg(&cp);
        q = dmp_neg(&q, u, k);
    }
    Ok((cp, cq, p, q))
}

/// `dmp_cancel(f, g, u, K)`: `(p, q)` with `f/g = p/q` in lowest terms.
pub fn dmp_cancel(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, Dmp)> {
    let (cp, cq, p, q) = dmp_cancel_parts(f, g, u, k)?;
    let conv = |c: &Coef| {
        if !(k.is_field() && k.has_assoc_ring()) {
            return c.clone();
        }
        crate::domain::or_stopped(k.convert_from(c, &k.get_ring()), || k.one())
    };
    Ok((
        dmp_mul_ground(&p, &conv(&cp), u, k),
        dmp_mul_ground(&q, &conv(&cq), u, k),
    ))
}

mod modular;
pub use modular::dmp_zz_modular_resultant;
