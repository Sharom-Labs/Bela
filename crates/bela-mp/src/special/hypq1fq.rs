//! `ctx._hypq1fq` (`3F2`, `4F3`, ...) and `ctx._hyp_borel` (`p > q+1`)
//! of `mpmath/functions/hypergeometric.py`.
//!
//! For `q+1Fq` on `1 <= |z| < 1.1` mpmath uses a convergence-accelerated
//! summation (`nsum`, Euler-Maclaurin). Here it is [`by_euler_transform`], and
//! `NotImplementedError` near 1. The Borel-sum quadrature for divergent series
//! isn't ported, and those cases return `NoConvergence`.

use super::ctx::{Er, Kw, PrecGuard, R, add_prec, prec};
use super::elem::fneg_exact;
use super::hyp_euler::by_euler_transform;
use super::hyper::{hyper, hypsum_params};
use super::hypercomb::{Term, hypercomb, term};
use super::hypsum::Param;
use super::value::V;

/// Python's `sum(xs)` (starting from the integer 0).
fn pysum(xs: &[V]) -> V {
    xs.iter().fold(V::int(0), |s, x| &s + x)
}

/// `ctx._hypq1fq(p, q, a_s, b_s, z)`.
pub(crate) fn hypq1fq(a_p: &[Param], b_p: &[Param], z: &V, kw: &Kw) -> R<V> {
    let (p, q) = (a_p.len(), b_p.len());
    let a_s: Vec<V> = a_p.iter().map(|x| x.0.clone()).collect();
    let b_s: Vec<V> = b_p.iter().map(|x| x.0.clone()).collect();
    let absz = z.abs();
    let ispoly = a_s.iter().any(|a| a.isint() && a.lei(0));
    if absz.lti(1) || ispoly {
        match hypsum_params(a_p, b_p, z, kw) {
            Err(Er::NoConv(_)) if !(absz.gt(&V::f(1.1)) || ispoly) => {}
            r => return r,
        }
    }
    if z.eqi(1) {
        let s = (pysum(&b_s) - pysum(&a_s)).re();
        if s.lei(0) {
            return Ok(hyper(&a_s, &b_s, &V::f(0.9), kw)? * V::inf());
        }
    }
    if (p, q) == (3, 2) && (z - 1).abs().lt(&V::f(0.05)) {
        // mpmath sums a series of 2F1 values with nsum here.
        return Err(Er::NotImpl);
    }
    if absz.lt(&V::f(1.1)) && z.re_().lei(1) {
        // mpmath uses nsum / Euler-Maclaurin summation here.
        return by_euler_transform(&a_s, &b_s, z);
    }
    // 1/z transformation.
    let h = |args: &[V]| -> R<Vec<Term>> {
        let a_s = &args[..p];
        let b_s = &args[p..];
        let recz = V::one().div(z)?;
        let negz = fneg_exact(z);
        let mut ts = Vec::with_capacity(q + 1);
        for k in 0..=q {
            let ak = &a_s[k];
            let mut gn: Vec<V> = b_s.to_vec();
            gn.push(ak.clone());
            gn.extend((0..=q).filter(|&j| j != k).map(|j| &a_s[j] - ak));
            let mut gd: Vec<V> = a_s.to_vec();
            gd.extend((0..q).map(|j| &b_s[j] - ak));
            let mut fnum = vec![ak.clone()];
            fnum.extend((0..q).map(|j| ak - &b_s[j] + 1));
            let fden: Vec<V> = (0..=q)
                .filter(|&j| j != k)
                .map(|j| 1 - &a_s[j] + ak)
                .collect();
            ts.push(term(
                vec![negz.clone()],
                vec![-ak],
                gn,
                gd,
                fnum,
                fden,
                recz.clone(),
            ));
        }
        Ok(ts)
    };
    let params: Vec<V> = a_s.iter().chain(&b_s).cloned().collect();
    hypercomb(h, &params, kw)
}

/// `ctx._hyp_borel(p, q, a_s, b_s, z)`.
pub(crate) fn hyp_borel(a_p: &[Param], b_p: &[Param], z: &V, kw: &Kw) -> R<V> {
    let mut kw = kw.clone();
    kw.maxterms = Some(kw.maxterms.unwrap_or(prec()));
    match hypsum_params(a_p, b_p, z, &kw) {
        Err(Er::NoConv(_)) => {}
        r => return r,
    }
    let a_s: Vec<V> = a_p.iter().map(|x| x.0.clone()).collect();
    let b_s: Vec<V> = b_p.iter().map(|x| x.0.clone()).collect();
    let g = PrecGuard::new();
    let tol = V::eps().div(&V::int(4))?;
    add_prec(10);
    let mut t = V::one();
    let mut s = V::one();
    let mut k: i64 = 1;
    while k < prec() {
        for a in &a_s {
            t = &t * (a + (k - 1));
        }
        for b in &b_s {
            t = t.div(&(b + (k - 1)))?;
        }
        t = &t * z;
        t = t.div(&V::int(k))?;
        s = &s + &t;
        if t.abs().le(&tol) {
            return Ok(s);
        }
        k += 1;
    }
    drop(g);
    // mpmath falls back to a Borel-sum quadrature here.
    Err(Er::NoConv(""))
}
