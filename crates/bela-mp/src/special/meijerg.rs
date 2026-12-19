//! The Meijer G-function `ctx.meijerg(a_s, b_s, z, r)`
//! (`mpmath/functions/hypergeometric.py`), as a `hypercomb` of the
//! residue series at the poles of the `b` (or `a`) gamma factors.

use super::ctx::{Kw, R};
use super::hypercomb::{Term, hypercomb, term};
use super::value::V;

/// `ctx.meijerg([an, ap], [bm, bq], z, r)`.
pub(crate) fn meijerg(an: &[V], ap: &[V], bm: &[V], bq: &[V], z: &V, r: &V) -> R<V> {
    let z = z.cv();
    if let Some(value) = logarithmic_reduction(an, ap, bm, bq, &z, r) {
        return value;
    }
    let n = an.len();
    let p = n + ap.len();
    let m = bm.len();
    let q = m + bq.len();
    let a: Vec<V> = an.iter().chain(ap).map(V::cv).collect();
    let b: Vec<V> = bm.iter().chain(bq).map(V::cv).collect();
    let series = if p > q || (p == q && m + n == p && z.abs().gti(1)) {
        2
    } else {
        1
    };
    let sign = |e: usize, f: usize| (-V::one()).pow(&V::int(e as i64 - f as i64 - n as i64));
    let h = |args: &[V]| -> R<Vec<Term>> {
        let a = &args[..p];
        let b = &args[p..];
        let mut terms = Vec::new();
        if series == 1 {
            for k in 0..m {
                let expts = vec![b[k].div(r)?];
                let mut gn: Vec<V> = (0..m).filter(|&j| j != k).map(|j| &b[j] - &b[k]).collect();
                gn.extend((0..n).map(|j| 1 - &a[j] + &b[k]));
                let mut gd: Vec<V> = (n..p).map(|j| &a[j] - &b[k]).collect();
                gd.extend((m..q).map(|j| 1 - &b[j] + &b[k]));
                let hn: Vec<V> = (0..p).map(|j| 1 - &a[j] + &b[k]).collect();
                let hd: Vec<V> = (0..q)
                    .filter(|&j| j != k)
                    .map(|j| 1 - &b[j] + &b[k])
                    .collect();
                let hz = sign(p, m)? * z.pow(&V::one().div(r)?)?;
                terms.push(term(vec![z.clone()], expts, gn, gd, hn, hd, hz));
            }
        } else {
            for k in 0..n {
                let expts = if r.eqi(1) {
                    vec![&a[k] - 1]
                } else {
                    vec![(&a[k] - 1).div(&r.cv())?]
                };
                let mut gn: Vec<V> = (0..n).filter(|&j| j != k).map(|j| &a[k] - &a[j]).collect();
                gn.extend((0..m).map(|j| 1 - &a[k] + &b[j]));
                let mut gd: Vec<V> = (m..q).map(|j| &a[k] - &b[j]).collect();
                gd.extend((n..p).map(|j| 1 - &a[k] + &a[j]));
                let hn: Vec<V> = (0..q).map(|j| 1 - &a[k] + &b[j]).collect();
                let hd: Vec<V> = (0..p)
                    .filter(|&j| j != k)
                    .map(|j| 1 + &a[j] - &a[k])
                    .collect();
                let hz = sign(q, m)?.div(&z.pow(&V::one().div(r)?)?)?;
                terms.push(term(vec![z.clone()], expts, gn, gd, hn, hd, hz));
            }
        }
        Ok(terms)
    };
    let params: Vec<V> = a.iter().chain(&b).cloned().collect();
    hypercomb(h, &params, &Kw::default())
}
// For these parameters the Mellin-Barnes integrand, without z**s,
// reduces by reflection and Gamma(1+s) = s*Gamma(s) to
// 2*pi**2 / (s*sin(2*pi*s)), on 0 < Re(s) < 1/2. These are the
// Mellin coefficients of 2*pi*log(1 + sqrt(z)) for positive z.
// At z = 1 the separate zero-balanced residue series diverge even
// though their sum is finite. Evaluate the combined form instead.
fn logarithmic_reduction(an: &[V], ap: &[V], bm: &[V], bq: &[V], z: &V, r: &V) -> Option<R<V>> {
    use super::ctx::{RND, prec};
    use crate::context::{MpNum, c99::log1p};
    use crate::mpf::{mpf_mul, mpf_shift, mpf_sqrt};

    let V::R(x) = z else { return None };
    if x.is_special() || x.sign != 0 || x.is_zero() || !r.eqi(1) {
        return None;
    }
    let half = V::q(1, 2);
    let is_half = |v: &&V| v.eq(&half);
    let is_one = |v: &&V| v.eqi(1);
    if !ap.is_empty()
        || !matches!(bq, [zero] if zero.eqi(0))
        || an.len() != 3
        || bm.len() != 2
        || an.iter().filter(is_half).count() != 1
        || an.iter().filter(is_one).count() != 2
        || bm.iter().filter(is_half).count() != 1
        || bm.iter().filter(is_one).count() != 1
    {
        return None;
    }
    Some((|| {
        let wp = prec() + 12;
        let x = MpNum::R(mpf_sqrt(x, wp, RND)?);
        let MpNum::R(log) = log1p(&x, wp)? else {
            unreachable!("positive real logarithm")
        };
        let two_pi = mpf_shift(&crate::elefun::mpf_pi(wp, RND), 1);
        Ok(V::R(mpf_mul(&two_pi, &log, prec(), RND)))
    })())
}
