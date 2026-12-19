//! Factoring over algebraic number fields (Trager's algorithm,
//! `dup_sqf_norm` and `dup_ext_factor` of `sympy/polys/sqfreetools.py`
//! and `factortools.py`); the multivariate ones in [`multi`], the norms and
//! `dmp_lift` in [`lift`], the norm itself in [`norm`].

mod lift;
mod multi;
mod norm;

pub use lift::{dmp_alg_inject, dmp_lift};
pub(crate) use multi::dmp_ext_factor_polling;
pub use multi::{dmp_ext_factor, dmp_norm, dmp_sqf_norm};

use std::sync::Arc;

use num_rational::BigRational;

use crate::anp::AlgDom;
use crate::densebasic::{Dmp, dup_convert, dup_degree, dup_lc};
use crate::densetools::{dup_monic, dup_shift};
use crate::domain::{Coef, Dom, PResult};
use crate::euclidtools::dup_inner_gcd;
use crate::factortools::{Factors, dup_factor_list_include, dup_trial_division};
use crate::sqfreetools::{dup_sqf_p, dup_sqf_part};

/// `dup_sqf_norm(f, K)`: `(s, f(x - s*a), norm)` with a square-free norm.
pub fn dup_sqf_norm(f: &[Coef], k: &Arc<AlgDom>) -> PResult<(i64, Vec<Coef>, Vec<Coef>)> {
    let q = Dom::QQ;
    let kd = Dom::Alg(k.clone());
    let unit = Coef::Alg(Arc::new(vec![
        BigRational::from_integer(1.into()),
        BigRational::default(),
    ]));
    let neg_unit = kd.neg(&unit);
    let mut f = f.to_vec();
    let mut s = 0;
    loop {
        let r = norm::norm(&Dmp::L(f.clone()), 0, &k.modulus)?;
        let r = r.leaf().clone();
        if dup_sqf_p(&r, &q)? {
            return Ok((s, f, r));
        }
        f = dup_shift(&f, &neg_unit, &kd);
        s += 1;
    }
}

/// `dup_ext_factor(f, K)`: the factorization over an algebraic field.
pub fn dup_ext_factor(f: &[Coef], k: &Arc<AlgDom>) -> PResult<(Coef, Factors<Vec<Coef>>)> {
    let kd = Dom::Alg(k.clone());
    let q = Dom::QQ;
    let n = dup_degree(f);
    let lc = dup_lc(f, &kd);
    let f = dup_monic(f, &kd)?;
    if n <= 0 {
        return Ok((lc, vec![]));
    }
    if n == 1 {
        return Ok((lc, vec![(f, 1)]));
    }
    let big_f = f.clone();
    let f = dup_sqf_part(&f, &kd)?;
    let (s, mut g, r) = dup_sqf_norm(&f, k)?;
    let factors = dup_factor_list_include(&r, &q)?;
    if factors.len() == 1 {
        let m = n / dup_degree(&f);
        return Ok((lc, vec![(f, m as usize)]));
    }
    let unit = Coef::Alg(Arc::new(vec![
        BigRational::from_integer(1.into()),
        BigRational::default(),
    ]));
    let h_shift = kd.mul(&kd.from_int(s), &unit);
    let mut out = vec![];
    for (factor, _) in factors {
        let h = dup_convert(&factor, &q, &kd);
        let (h, _, cfg) = dup_inner_gcd(&h, &g, &kd)?;
        g = cfg;
        out.push(dup_shift(&h, &h_shift, &kd));
    }
    let result = dup_trial_division(&big_f, &out, &kd)?;
    Ok((lc, result))
}
