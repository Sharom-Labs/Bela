//! Square-free decomposition, from `sympy/polys/sqfreetools.py`.
//!
//! The finite-field and algebraic-field parts (`*_gf_*`, `*_sqf_norm`,
//! `dmp_norm`) wait for those domains.

use std::collections::BTreeMap;

use crate::densearith::{
    dmp_mul, dmp_mul_ground, dmp_neg, dmp_quo, dmp_sub, dup_mul, dup_mul_ground, dup_neg, dup_quo,
    dup_sub,
};
use crate::densebasic::{
    Dmp, dmp_degree, dmp_degree_in, dmp_ground, dmp_ground_lc, dmp_zero_p, dup_degree, dup_lc,
    dup_strip,
};
use crate::densetools::{
    dmp_diff, dmp_diff_in, dmp_ground_monic, dmp_ground_primitive, dup_diff, dup_monic,
    dup_primitive, dup_shift,
};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::euclidtools::{dmp_gcd, dmp_inner_gcd, dmp_primitive, dup_gcd, dup_inner_gcd};

/// Square-free factors with their multiplicities.
pub type SqfList<P> = Vec<(P, usize)>;

/// `dup_sqf_p(f, K)`: whether `f` is square-free.
pub fn dup_sqf_p(f: &[Coef], k: &Dom) -> PResult<bool> {
    if f.is_empty() {
        return Ok(true);
    }
    Ok(dup_degree(&dup_gcd(f, &dup_diff(f, 1, k), k)?) == 0)
}

/// `dmp_sqf_p(f, u, K)`.
pub fn dmp_sqf_p(f: &Dmp, u: usize, k: &Dom) -> PResult<bool> {
    if dmp_zero_p(f, u) {
        return Ok(true);
    }
    for i in 0..=u {
        let fp = dmp_diff_in(f, 1, i, u, k)?;
        if dmp_zero_p(&fp, u) {
            continue;
        }
        let gcd = dmp_gcd(f, &fp, u, k)?;
        if dmp_degree_in(&gcd, i, u) != 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `dup_sqf_part(f, K)`: the square-free part.
pub fn dup_sqf_part(f: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    if k.is_ff() {
        return crate::gfdomain::dup_gf_sqf_part(f, k);
    }
    if f.is_empty() {
        return Ok(vec![]);
    }
    let f = if k.is_negative(&dup_lc(f, k)) {
        dup_neg(f, k)
    } else {
        f.to_vec()
    };
    let df = dup_diff(&f, 1, k);
    // The part is primitive with a positive leading coefficient whichever
    // way the gcd is computed (up to a constant); the heuristic gcd of a
    // large polynomial evaluates it at integers thousands of bits long.
    if matches!(k, Dom::ZZ)
        && f.len() > MODULAR_SQF_MIN_LEN
        && let Some(h) = crate::euclidtools::modgcd_zz::primitive_gcd(
            &f.iter().map(|c| c.as_int().clone()).collect::<Vec<_>>(),
            &df.iter().map(|c| c.as_int().clone()).collect::<Vec<_>>(),
        )
    {
        let h: Vec<Coef> = h.into_iter().map(Coef::Int).collect();
        return Ok(dup_primitive(&dup_quo(&f, &h, k)?, k)?.1);
    }
    let gcd = dup_gcd(&f, &df, k)?;
    let sqf = dup_quo(&f, &gcd, k)?;
    if k.is_field() {
        dup_monic(&sqf, k)
    } else {
        Ok(dup_primitive(&sqf, k)?.1)
    }
}

/// Polynomials longer than this get the multimodular gcd in
/// [`dup_sqf_part`].
const MODULAR_SQF_MIN_LEN: usize = 48;

/// `dmp_sqf_part(f, u, K)`.
pub fn dmp_sqf_part(f: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_sqf_part(f.leaf(), k)?));
    }
    if k.is_ff() {
        return Err(crate::gfdomain::multivariate());
    }
    if dmp_zero_p(f, u) {
        return Ok(f.clone());
    }
    let f = if k.is_negative(&dmp_ground_lc(f, u, k)) {
        dmp_neg(f, u, k)
    } else {
        f.clone()
    };
    let mut gcd = f.clone();
    for i in 0..=u {
        gcd = dmp_gcd(&gcd, &dmp_diff_in(&f, 1, i, u, k)?, u, k)?;
    }
    let sqf = dmp_quo(&f, &gcd, u, k)?;
    if k.is_field() {
        dmp_ground_monic(&sqf, u, k)
    } else {
        Ok(dmp_ground_primitive(&sqf, u, k)?.1)
    }
}

/// `dup_sqf_list(f, K, all)`: Yun's algorithm.
pub fn dup_sqf_list(f: &[Coef], k: &Dom, all: bool) -> PResult<(Coef, SqfList<Vec<Coef>>)> {
    if k.is_ff() {
        return crate::gfdomain::dup_gf_sqf_list(f, k, all);
    }
    let (mut coeff, mut f) = if k.is_field() {
        (dup_lc(f, k), dup_monic(f, k)?)
    } else {
        dup_primitive(f, k)?
    };
    if !k.is_field() && k.is_negative(&dup_lc(&f, k)) {
        f = dup_neg(&f, k);
        coeff = k.neg(&coeff);
    }
    if dup_degree(&f) <= 0 {
        return Ok((coeff, vec![]));
    }
    let mut result = vec![];
    let mut i = 1;
    let h = dup_diff(&f, 1, k);
    let (_, mut p, mut q) = dup_inner_gcd(&f, &h, k)?;
    loop {
        let d = dup_diff(&p, 1, k);
        let h = dup_sub(&q, &d, k);
        if h.is_empty() {
            result.push((p, i));
            break;
        }
        let (g, np, nq) = dup_inner_gcd(&p, &h, k)?;
        (p, q) = (np, nq);
        if all || dup_degree(&g) > 0 {
            result.push((g, i));
        }
        i += 1;
    }
    Ok((coeff, result))
}

/// `dup_sqf_list_include(f, K, all)`: the factors with the coefficient
/// multiplied into the first.
pub fn dup_sqf_list_include(f: &[Coef], k: &Dom, all: bool) -> PResult<SqfList<Vec<Coef>>> {
    let (coeff, factors) = dup_sqf_list(f, k, all)?;
    if factors.first().is_some_and(|(_, m)| *m == 1) {
        let g = dup_mul_ground(&factors[0].0, &coeff, k);
        let mut out = vec![(g, 1)];
        out.extend(factors.into_iter().skip(1));
        return Ok(out);
    }
    let mut out = vec![(dup_strip(vec![coeff]), 1)];
    out.extend(factors);
    Ok(out)
}

/// `dmp_sqf_list(f, u, K, all)`.
pub fn dmp_sqf_list(f: &Dmp, u: usize, k: &Dom, all: bool) -> PResult<(Coef, SqfList<Dmp>)> {
    if u == 0 {
        let (c, fs) = dup_sqf_list(f.leaf(), k, all)?;
        return Ok((c, fs.into_iter().map(|(p, m)| (Dmp::L(p), m)).collect()));
    }
    if k.is_ff() {
        return Err(crate::gfdomain::multivariate());
    }
    let (mut coeff, mut f) = if k.is_field() {
        (dmp_ground_lc(f, u, k), dmp_ground_monic(f, u, k)?)
    } else {
        dmp_ground_primitive(f, u, k)?
    };
    if !k.is_field() && k.is_negative(&dmp_ground_lc(&f, u, k)) {
        f = dmp_neg(&f, u, k);
        coeff = k.neg(&coeff);
    }
    let deg = dmp_degree(&f, u);
    if deg < 0 {
        return Ok((coeff, vec![]));
    }
    // Yun's algorithm needs `f` primitive in its main variable.
    let (content, f) = dmp_primitive(&f, u, k)?;
    let mut result: BTreeMap<usize, Dmp> = BTreeMap::new();
    if deg != 0 {
        let h = dmp_diff(&f, 1, u, k);
        let (_, mut p, mut q) = dmp_inner_gcd(&f, &h, u, k)?;
        let mut i = 1;
        loop {
            let d = dmp_diff(&p, 1, u, k);
            let h = dmp_sub(&q, &d, u, k);
            if dmp_zero_p(&h, u) {
                result.insert(i, p);
                break;
            }
            let (g, np, nq) = dmp_inner_gcd(&p, &h, u, k)?;
            (p, q) = (np, nq);
            if all || dmp_degree(&g, u) > 0 {
                result.insert(i, g);
            }
            i += 1;
        }
    }
    let (coeff_content, result_content) = dmp_sqf_list(&content, u - 1, k, all)?;
    coeff = k.mul(&coeff, &coeff_content);
    // Merge the content's factors by multiplicity.
    for (fac, i) in result_content {
        let fac = Dmp::N(vec![fac]);
        let merged = match result.get(&i) {
            Some(r) => dmp_mul(r, &fac, u, k),
            None => fac,
        };
        result.insert(i, merged);
    }
    Ok((coeff, result.into_iter().map(|(i, p)| (p, i)).collect()))
}

/// `dmp_sqf_list_include(f, u, K, all)`.
pub fn dmp_sqf_list_include(f: &Dmp, u: usize, k: &Dom, all: bool) -> PResult<SqfList<Dmp>> {
    if u == 0 {
        let fs = dup_sqf_list_include(f.leaf(), k, all)?;
        return Ok(fs.into_iter().map(|(p, m)| (Dmp::L(p), m)).collect());
    }
    let (coeff, factors) = dmp_sqf_list(f, u, k, all)?;
    if factors.first().is_some_and(|(_, m)| *m == 1) {
        let g = dmp_mul_ground(&factors[0].0, &coeff, u, k);
        let mut out = vec![(g, 1)];
        out.extend(factors.into_iter().skip(1));
        return Ok(out);
    }
    let mut out = vec![(dmp_ground(&coeff, u), 1)];
    out.extend(factors);
    Ok(out)
}

/// `dup_gff_list(f, K)`: the greatest factorial factorization.
pub fn dup_gff_list(f: &[Coef], k: &Dom) -> PResult<SqfList<Vec<Coef>>> {
    if f.is_empty() {
        return Err(PolyError::Value(
            "greatest factorial factorization doesn't exist for a zero polynomial".into(),
        ));
    }
    let f = dup_monic(f, k)?;
    if dup_degree(&f) == 0 {
        return Ok(vec![]);
    }
    let mut g = dup_gcd(&f, &dup_shift(&f, &k.one(), k), k)?;
    let mut hs = dup_gff_list(&g, k)?;
    for (h, m) in hs.iter_mut() {
        g = dup_mul(&g, &dup_shift(h, &k.neg(&k.from_int(*m as i64)), k), k);
        *m += 1;
    }
    let f = dup_quo(&f, &g, k)?;
    if dup_degree(&f) == 0 {
        return Ok(hs);
    }
    let mut out = vec![(f, 1)];
    out.extend(hs);
    Ok(out)
}
