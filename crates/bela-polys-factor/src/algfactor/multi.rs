//! Trager's algorithm in several variables: `dmp_norm`, `dmp_sqf_norm`
//! (`sympy/polys/sqfreetools.py`) and `dmp_ext_factor`
//! (`factortools.py`).

use std::sync::Arc;

use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use super::{dup_ext_factor, dup_sqf_norm};
use crate::anp::AlgDom;
use crate::densebasic::{Dmp, dmp_convert, dmp_degree_list, dmp_ground_lc};
use crate::densetools::{dmp_ground_monic, dmp_shift};
use crate::domain::{Coef, Dom, PResult};
use crate::euclidtools::dmp_inner_gcd;
use crate::factortools::{Factors, dmp_factor_list_include, dmp_trial_division};
use crate::sqfreetools::{dmp_sqf_p, dmp_sqf_part};

/// `dmp_norm(f, u, K)`: `res_a(minpoly(a), f)`, over `QQ`.
pub fn dmp_norm(f: &Dmp, u: usize, k: &Arc<AlgDom>) -> PResult<Dmp> {
    super::norm::norm(f, u, &k.modulus)
}

/// `K.unit`: the generator of the field.
fn unit() -> Coef {
    Coef::Alg(Arc::new(vec![
        BigRational::from_integer(1.into()),
        BigRational::default(),
    ]))
}

/// `dmp_sqf_norm(f, u, K)`: `(s, f(x - s*a), norm)` with a square-free
/// norm, trying the shifts of `_dmp_sqf_norm_shifts` in order.
#[allow(clippy::type_complexity)]
pub fn dmp_sqf_norm(f: &Dmp, u: usize, k: &Arc<AlgDom>) -> PResult<(Vec<i64>, Dmp, Dmp)> {
    dmp_sqf_norm_polling(f, u, k, &mut || Ok(()))
}

#[allow(clippy::type_complexity)]
fn dmp_sqf_norm_polling(
    f: &Dmp,
    u: usize,
    k: &Arc<AlgDom>,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Vec<i64>, Dmp, Dmp)> {
    if u == 0 {
        let (s, g, r) = dup_sqf_norm(f.leaf(), k)?;
        return Ok((vec![s], Dmp::L(g), Dmp::L(r)));
    }
    let kd = Dom::Alg(k.clone());
    let n = u + 1;
    let mut try_shift = |s: &[i64]| -> PResult<Option<(Vec<i64>, Dmp, Dmp)>> {
        poll()?;
        let a: Vec<Coef> = s
            .iter()
            .map(|si| kd.mul(&kd.from_int(-si), &unit()))
            .collect();
        let fs = dmp_shift(f, &a, u, &kd);
        let r = dmp_norm(&fs, u, k)?;
        if dmp_sqf_p(&r, u, &Dom::QQ)? {
            return Ok(Some((s.to_vec(), fs, r)));
        }
        Ok(None)
    };
    if let Some(r) = try_shift(&vec![0; n])? {
        return Ok(r);
    }
    let d = dmp_degree_list(f, u);
    let mut idx: Vec<(i64, usize)> = d.iter().copied().zip(0..n).collect();
    idx.sort();
    for (di, i) in idx {
        if di > 0 {
            let mut s1 = vec![0; n];
            s1[i] = 1;
            if let Some(r) = try_shift(&s1)? {
                return Ok(r);
            }
        }
    }
    let mut j = 0;
    loop {
        j += 1;
        if let Some(r) = try_shift(&vec![j; n])? {
            return Ok(r);
        }
    }
}

/// `dmp_ext_factor(f, u, K)`: the factorization over an algebraic field.
pub fn dmp_ext_factor(f: &Dmp, u: usize, k: &Arc<AlgDom>) -> PResult<(Coef, Factors<Dmp>)> {
    dmp_ext_factor_polling(f, u, k, &mut || Ok(()))
}

pub(crate) fn dmp_ext_factor_polling(
    f: &Dmp,
    u: usize,
    k: &Arc<AlgDom>,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    if u == 0 {
        let (c, fs) = dup_ext_factor(f.leaf(), k)?;
        return Ok((c, fs.into_iter().map(|(g, m)| (Dmp::L(g), m)).collect()));
    }
    if let [a, b, c] = k.modulus.as_slice()
        && a.is_one()
        && b.is_zero()
        && c.is_one()
        && let Some(split) =
            crate::factortools::split_rational_before_extension(f, u, &Dom::Alg(k.clone()), |p| {
                dmp_ext_factor_unsplit(p, u, k, poll)
            })?
    {
        return Ok(split);
    }
    dmp_ext_factor_unsplit(f, u, k, poll)
}

fn dmp_ext_factor_unsplit(
    f: &Dmp,
    u: usize,
    k: &Arc<AlgDom>,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    poll()?;
    let kd = Dom::Alg(k.clone());
    let lc = dmp_ground_lc(f, u, &kd);
    let f = dmp_ground_monic(f, u, &kd)?;
    if dmp_degree_list(&f, u).iter().all(|d| *d <= 0) {
        return Ok((lc, vec![]));
    }
    let big_f = f.clone();
    let f = dmp_sqf_part(&f, u, &kd)?;
    let (s, mut g, r) = dmp_sqf_norm_polling(&f, u, k, poll)?;
    poll()?;
    let factors = dmp_factor_list_include(&r, u, &Dom::QQ)?;
    let factors: Vec<Dmp> = if factors.len() == 1 {
        vec![f]
    } else {
        let a: Vec<Coef> = s
            .iter()
            .map(|si| kd.mul(&kd.from_int(*si), &unit()))
            .collect();
        let mut out = Vec::with_capacity(factors.len());
        for (factor, _) in factors {
            poll()?;
            let h = dmp_convert(&factor, u, &Dom::QQ, &kd);
            let (h, _, cfg) = dmp_inner_gcd(&h, &g, u, &kd)?;
            g = cfg;
            out.push(dmp_shift(&h, &a, u, &kd));
        }
        out
    };
    Ok((lc, dmp_trial_division(&big_f, &factors, u, &kd)?))
}
