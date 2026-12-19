//! `ctx._hyp1f2`, `ctx._hyp2f2` and `ctx._hyp2f3`
//! (`mpmath/functions/hypergeometric.py`): direct summation, or for large
//! `|z|` the asymptotic expansions (in terms of `3F0`, `3F1` and `4F1`)
//! evaluated through `hypercomb`.

use super::ctx::{Er, Kw, PrecGuard, R, add_prec, prec};
use super::elem::{exp, expj, power, sqrt};
use super::hyper::hypsum_params;
use super::hypercomb::{Term, hypercomb, term};
use super::hypsum::Param;
use super::value::V;

/// Runs an asymptotic expansion at `prec + extra`, falling back to direct
/// summation on `NoConvergence`. The expansion's value is returned at the
/// raised precision, as mpmath does.
fn asymptotic<F>(
    extra: i64,
    params: &[V],
    h: F,
    a_s: &[Param],
    b_s: &[Param],
    z: &V,
    kw: &Kw,
) -> R<V>
where
    F: Fn(&[V]) -> R<Vec<Term>>,
{
    let g = PrecGuard::new();
    add_prec(extra);
    let kw2 = Kw {
        force_series: true,
        maxterms: Some(4 * prec()),
        ..Kw::default()
    };
    match hypercomb(h, params, &kw2) {
        Ok(v) => {
            let real = params.iter().all(V::is_real_type) && z.is_real_type();
            return Ok(if real { v.re() } else { v });
        }
        Err(Er::NoConv(_)) => {}
        Err(e) => return Err(e),
    }
    drop(g);
    hypsum_params(a_s, b_s, z, kw)
}

/// The convergence test of the asymptotic loops.
fn small(t: &V) -> bool {
    t.abs().lt(&(V::f(0.1) * V::eps()))
}

fn stalled(k: i64, tprev: &V, t1: &V) -> R<bool> {
    Ok(k > 5 && tprev.abs().div(&t1.abs())?.lt(&V::f(1.5)))
}

/// `ctx._hyp2f2(a_s, b_s, z)`.
pub(crate) fn hyp2f2(a_s: &[Param], b_s: &[Param], z: &V, kw: &Kw) -> R<V> {
    let absz = z.abs();
    let can_use = !kw.force_series && absz.mag().is_some_and(|m| m > 3);
    if !can_use {
        return hypsum_params(a_s, b_s, z, kw);
    }
    let h = |p: &[V]| -> R<Vec<Term>> {
        let (a1, a2, b1, b2) = (&p[0], &p[1], &p[2], &p[3]);
        let x = a1 + a2 - b1 - b2;
        let a2s = a1 + a2;
        let b2s = b1 + b2;
        let mut c = vec![V::one(), (&a2s - 1) * &x + b1 * b2 - a1 * a2];
        let mut s1 = V::int(0);
        let mut k: i64 = 0;
        let mut tprev = V::int(0);
        loop {
            if k as usize >= c.len() {
                let uu1 = 1 - &b2s + 2 * a1 + a1.pow(&V::int(2))? + 2 * a2 + a2.pow(&V::int(2))?
                    - &a2s * &b2s
                    + a1 * a2
                    + b1 * b2
                    + (2 * &b2s - 3 * (&a2s + 1)) * k
                    + 2 * k * k;
                let uu2 = (k - &a2s + b1 - 1) * (k - &a2s + b2 - 1) * (k - &x - 2);
                let ck = V::one().div(&V::int(k))?
                    * (&uu1 * &c[k as usize - 1] - &uu2 * &c[k as usize - 2]);
                c.push(ck);
            }
            let t1 = &c[k as usize] * z.pow(&V::int(-k))?;
            if small(&t1) {
                break;
            }
            if stalled(k, &tprev, &t1)? {
                return Err(Er::NoConv(""));
            }
            s1 = &s1 + &t1;
            tprev = t1;
            k += 1;
        }
        let s = exp(z)? * &s1;
        let mz = -z;
        let rz = V::int(-1).div(z)?;
        Ok(vec![
            term(
                vec![z.clone(), s],
                vec![x, V::int(1)],
                vec![b1.clone(), b2.clone()],
                vec![a1.clone(), a2.clone()],
                vec![],
                vec![],
                V::int(0),
            ),
            term(
                vec![mz.clone()],
                vec![-a1],
                vec![b1.clone(), b2.clone(), a2 - a1],
                vec![a2.clone(), b1 - a1, b2 - a1],
                vec![a1.clone(), a1 - b1 + 1, a1 - b2 + 1],
                vec![a1 - a2 + 1],
                rz.clone(),
            ),
            term(
                vec![mz],
                vec![-a2],
                vec![b1.clone(), b2.clone(), a1 - a2],
                vec![a1.clone(), b1 - a2, b2 - a2],
                vec![a2.clone(), a2 - b1 + 1, a2 - b2 + 1],
                vec![-a1 + a2 + 1],
                rz,
            ),
        ])
    };
    let params: Vec<V> = a_s.iter().chain(b_s).map(|p| p.0.clone()).collect();
    asymptotic(
        crate::mpf::precision(&z.mag().unwrap())?,
        &params,
        h,
        a_s,
        b_s,
        z,
        kw,
    )
}

/// `S = expj(pi*X + 2*sqrt(-z))*s1 + expj(-(pi*X + 2*sqrt(-z)))*s2`.
fn osc_sum(x: &V, z: &V, s1: &V, s2: &V) -> R<V> {
    let u = V::pi() * x + 2 * sqrt(&-z)?;
    Ok(expj(&u)? * s1 + expj(&-(V::pi() * x + 2 * sqrt(&-z)?))? * s2)
}

/// The terms `(-j)**k * 2**(-k) * w` and `j**k * 2**(-k) * w`.
fn osc_terms(k: i64, w: &V) -> R<(V, V)> {
    let two_k = V::R(crate::mpf::Mpf::two()).pow(&V::int(-k))?;
    let t1 = (-V::j()).pow(&V::int(k))? * &two_k * w;
    let t2 = V::j().pow(&V::int(k))? * &two_k * w;
    Ok((t1, t2))
}

/// The `can_use_asymptotic` test of `1F2` and `2F3`.
fn can_use_sqrt(z: &V, kw: &Kw) -> R<bool> {
    let absz = z.abs();
    Ok(!kw.force_series
        && absz.mag().is_some_and(|m| m > 19)
        && sqrt(&absz)?.gt(&V::f(1.5 * prec() as f64)))
}

/// `z and magz//2`. This is still a magnitude estimate, not a requested
/// working precision: tiny inputs can have arbitrarily negative magnitudes.
pub(super) fn half_mag(z: &V) -> R<crate::exponent::Exponent> {
    if !z.truthy() {
        return Ok(crate::exponent::Exponent::ZERO);
    }
    // ctx.mag returns an mpf, not an integer, for NaN and infinities.
    // Its floor division by Python's integer 2 is unsupported.
    if z.isnan() || z.isinf() {
        return Err(Er::Mp(crate::mpf::MpError::Type(
            "unsupported operand type(s) for //: 'mpf' and 'int'",
        )));
    }
    Ok(z.mag().expect("nonzero finite magnitude").div_euclid(2))
}

/// `ctx._hyp1f2(a_s, b_s, z)`.
pub(crate) fn hyp1f2(a_s: &[Param], b_s: &[Param], z: &V, kw: &Kw) -> R<V> {
    let extra = half_mag(z)?;
    if !can_use_sqrt(z, kw)? {
        return hypsum_params(a_s, b_s, z, kw);
    }
    let h = |p: &[V]| -> R<Vec<Term>> {
        let (a1, b1, b2) = (&p[0], &p[1], &p[2]);
        let q12 = V::q(1, 2);
        let q14 = V::q(1, 4);
        let q316 = V::q(3, 16);
        let x = &q12 * (a1 - b1 - b2 + &q12);
        let c1 = 2 * (&q14 * (3 * a1 + b1 + b2 - 2) * (a1 - b1 - b2) + b1 * b2 - &q316);
        let c2a =
            (b1 * b2 + &q14 * (a1 - b1 - b2) * (3 * a1 + b1 + b2 - 2) - &q316).pow(&V::int(2))?;
        let inner = -16 * (2 * a1 - 3) * b1 * b2
            + 4 * (a1 - b1 - b2) * (-8 * a1.pow(&V::int(2))? + 11 * a1 + b1 + b2 - 2)
            - 3;
        let c2 = 2 * c2a + V::q(1, 16) * inner;
        let mut c = vec![V::one(), c1, c2];
        let (mut s1, mut s2) = (V::int(0), V::int(0));
        let mut k: i64 = 0;
        let mut tprev = V::int(0);
        loop {
            if k as usize >= c.len() {
                let uu1 =
                    3 * k * k + (-6 * a1 + 2 * b1 + 2 * b2 - 4) * k + 3 * a1.pow(&V::int(2))?
                        - (b1 - b2).pow(&V::int(2))?
                        - 2 * a1 * (b1 + b2 - 2)
                        + &q14;
                let uu2 = (k - a1 + b1 - b2 - &q12)
                    * (k - a1 - b1 + b2 - &q12)
                    * (k - a1 + b1 + b2 - V::q(5, 2));
                let ck = V::one().div(&V::int(2 * k))?
                    * (&uu1 * &c[k as usize - 1] - &uu2 * &c[k as usize - 2]);
                c.push(ck);
            }
            let w = &c[k as usize] * (-z).pow(&V::f(-0.5 * k as f64))?;
            let (t1, t2) = osc_terms(k, &w)?;
            if small(&t1) {
                break;
            }
            if stalled(k, &tprev, &t1)? {
                return Err(Er::NoConv(""));
            }
            s1 = &s1 + &t1;
            s2 = &s2 + &t2;
            tprev = t1;
            k += 1;
        }
        let s = osc_sum(&x, z, &s1, &s2)?;
        Ok(vec![
            term(
                vec![V::f(0.5) * s, V::pi(), -z],
                vec![V::int(1), V::f(-0.5), x],
                vec![b1.clone(), b2.clone()],
                vec![a1.clone()],
                vec![],
                vec![],
                V::int(0),
            ),
            term(
                vec![-z],
                vec![-a1],
                vec![b1.clone(), b2.clone()],
                vec![b1 - a1, b2 - a1],
                vec![a1.clone(), a1 - b1 + 1, a1 - b2 + 1],
                vec![],
                V::int(1).div(z)?,
            ),
        ])
    };
    let params: Vec<V> = a_s.iter().chain(b_s).map(|p| p.0.clone()).collect();
    asymptotic(crate::mpf::precision(&extra)?, &params, h, a_s, b_s, z, kw)
}

/// `ctx._hyp2f3(a_s, b_s, z)`.
pub(crate) fn hyp2f3(a_s: &[Param], b_s: &[Param], z: &V, kw: &Kw) -> R<V> {
    let extra = half_mag(z)?;
    if !can_use_sqrt(z, kw)? {
        return hypsum_params(a_s, b_s, z, kw);
    }
    let h = |p: &[V]| -> R<Vec<Term>> {
        let (a1, a2, b1, b2, b3) = (&p[0], &p[1], &p[2], &p[3], &p[4]);
        let q12 = V::q(1, 2);
        let q14 = V::q(1, 4);
        let x = &q12 * (a1 + a2 - b1 - b2 - b3 + &q12);
        let a2s = a1 + a2;
        let b3s = b1 + b2 + b3;
        let aa = a1 * a2;
        let bb = b1 * b2 + b3 * b2 + b1 * b3;
        let rr = b1 * b2 * b3;
        let c1 = 2 * (&bb - &aa + &q14 * (3 * &a2s + &b3s - 2) * (&a2s - &b3s) - V::q(3, 16));
        let inner = -16 * (2 * &a2s - 3) * (&bb - &aa)
            + 32 * &rr
            + 4 * (-8 * a2s.pow(&V::int(2))? + 11 * &a2s + 8 * &aa + &b3s - 2) * (&a2s - &b3s)
            - 3;
        let c2 = &q12 * c1.pow(&V::int(2))? + V::q(1, 16) * inner;
        let mut c = vec![V::one(), c1, c2];
        let (mut s1, mut s2) = (V::int(0), V::int(0));
        let mut k: i64 = 0;
        let mut tprev = V::int(0);
        loop {
            if k as usize >= c.len() {
                let x2 = 2 * &x;
                let uu1 = (k - &x2 - 3)
                    * (k - &x2 - 2 * b1 - 1)
                    * (k - &x2 - 2 * b2 - 1)
                    * (k - &x2 - 2 * b3 - 1);
                let km = V::int(k - 1);
                let uu2 = 4 * km.pow(&V::int(3))? - 6 * (4 * &x + &b3s) * km.pow(&V::int(2))?
                    + 2 * (24 * x.pow(&V::int(2))? + 12 * &b3s * &x + 4 * &bb + &b3s - 1) * &km
                    - 32 * x.pow(&V::int(3))?
                    - 24 * &b3s * x.pow(&V::int(2))?
                    - 4 * &bb
                    - 8 * &rr
                    - 4 * (4 * &bb + &b3s - 1) * &x
                    + 2 * &b3s
                    - 1;
                let uu3 = 5 * km.pow(&V::int(2))?
                    + 2 * (-10 * &x + &a2s - 3 * &b3s + 3) * &km
                    + 2 * &c[1];
                let ku = k as usize;
                let ck = V::one().div(&V::int(2 * k))?
                    * (&uu1 * &c[ku - 3] - &uu2 * &c[ku - 2] + &uu3 * &c[ku - 1]);
                c.push(ck);
            }
            let w = &c[k as usize] * power(&-z, &V::f(-0.5 * k as f64))?;
            let (t1, t2) = osc_terms(k, &w)?;
            if small(&t1) {
                break;
            }
            if stalled(k, &tprev, &t1)? {
                return Err(Er::NoConv(""));
            }
            s1 = &s1 + &t1;
            s2 = &s2 + &t2;
            tprev = t1;
            k += 1;
        }
        let s = osc_sum(&x, z, &s1, &s2)?;
        let rz = V::int(1).div(z)?;
        Ok(vec![
            term(
                vec![V::f(0.5) * s, V::pi(), -z],
                vec![V::int(1), V::f(-0.5), x],
                vec![b1.clone(), b2.clone(), b3.clone()],
                vec![a1.clone(), a2.clone()],
                vec![],
                vec![],
                V::int(0),
            ),
            term(
                vec![-z],
                vec![-a1],
                vec![b1.clone(), b2.clone(), b3.clone(), a2 - a1],
                vec![a2.clone(), b1 - a1, b2 - a1, b3 - a1],
                vec![a1.clone(), a1 - b1 + 1, a1 - b2 + 1, a1 - b3 + 1],
                vec![a1 - a2 + 1],
                rz.clone(),
            ),
            term(
                vec![-z],
                vec![-a2],
                vec![b1.clone(), b2.clone(), b3.clone(), a1 - a2],
                vec![a1.clone(), b1 - a2, b2 - a2, b3 - a2],
                vec![a2.clone(), a2 - b1 + 1, a2 - b2 + 1, a2 - b3 + 1],
                vec![-a1 + a2 + 1],
                rz,
            ),
        ])
    };
    let params: Vec<V> = a_s.iter().chain(b_s).map(|p| p.0.clone()).collect();
    asymptotic(crate::mpf::precision(&extra)?, &params, h, a_s, b_s, z, kw)
}
