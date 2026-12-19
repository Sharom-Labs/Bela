//! `ctx.hyper` (`mpmath/functions/hypergeometric.py`): parameter
//! conversion, elimination of common parameters, and dispatch to the
//! special-cased evaluators; also the small cases `0F0`, `1F0`, `0F1`,
//! `1F1`, `2F0` and `hyperu`.

use super::ctx::{Er, Kw, PrecGuard, R, add_prec, prec};
use super::elem::{exp, expjpi, fneg_exact, gamma, sinpi, sqrt};
use super::hyp2f1::hyp2f1;
use super::hypasym::{half_mag, hyp1f2, hyp2f2, hyp2f3};
use super::hypercomb::{hypercomb, term};
use super::hypq1fq::{hyp_borel, hypq1fq};
use super::hypsum::{Param, Ty, convert_param, hypsum};
use super::value::V;

/// Splits converted parameters into values and types.
pub(crate) fn unzip(ps: &[Param]) -> (Vec<V>, Vec<Ty>) {
    ps.iter().cloned().unzip()
}

/// `ctx.hypsum(p, q, types, coeffs, z)` for converted parameters.
pub(crate) fn hypsum_params(a_s: &[Param], b_s: &[Param], z: &V, kw: &Kw) -> R<V> {
    let all: Vec<Param> = a_s.iter().chain(b_s).cloned().collect();
    let (c, t) = unzip(&all);
    hypsum(a_s.len(), &t, &c, z, kw)
}

fn param_eq(x: &Param, y: &Param) -> bool {
    x.1 == y.1 && x.0.eq(&y.0)
}

/// `ctx.hyper(a_s, b_s, z, **kwargs)`.
pub(crate) fn hyper(a_s: &[V], b_s: &[V], z: &V, kw: &Kw) -> R<V> {
    let z = z.cv();
    let mut a_s: Vec<Param> = a_s.iter().map(convert_param).collect();
    let mut b_s: Vec<Param> = b_s.iter().map(convert_param).collect();
    let (mut p, mut q) = (a_s.len(), b_s.len());
    // Reduce degree by eliminating common parameters.
    let mut i = 0;
    while i < q && !a_s.is_empty() {
        let b = b_s[i].clone();
        if let Some(ai) = a_s.iter().position(|a| param_eq(a, &b))
            && !b.0.isnpint()
        {
            a_s.remove(ai);
            let bi = b_s.iter().position(|x| param_eq(x, &b)).unwrap();
            b_s.remove(bi);
            p -= 1;
            q -= 1;
        } else {
            i += 1;
        }
    }
    match (p, q) {
        (0, 1) => return hyp0f1(&b_s[0], &z, kw),
        (0, 0) => return exp(&z),
        (1, 1) => return hyp1f1(&a_s[0], &b_s[0], &z, kw),
        (1, 2) => return hyp1f2(&a_s, &b_s, &z, kw),
        (1, 0) => return hyp1f0(&a_s[0].0, &z),
        (2, 1) => return hyp2f1(&a_s, &b_s, &z, kw),
        (2, 2) => return hyp2f2(&a_s, &b_s, &z, kw),
        (2, 3) => return hyp2f3(&a_s, &b_s, &z, kw),
        (2, 0) => return hyp2f0(&a_s, &z, kw),
        _ => {}
    }
    if p == q + 1 {
        return hypq1fq(&a_s, &b_s, &z, kw);
    }
    if p > q + 1 && !kw.force_series {
        return hyp_borel(&a_s, &b_s, &z, kw);
    }
    hypsum_params(&a_s, &b_s, &z, kw)
}

/// `ctx._hyp1f0(a, z)`: `(1-z)**(-a)` (a wrapped function).
fn hyp1f0(a: &V, z: &V) -> R<V> {
    let g = PrecGuard::new();
    add_prec(10);
    let a = a.cv();
    let v = (1 - z).pow(&-&a)?;
    drop(g);
    Ok(v.pos())
}

/// `ctx._hyp0f1(b_s, z)`.
fn hyp0f1(b: &Param, z: &V, kw: &Kw) -> R<V> {
    let (b, btype) = b;
    let magz = if z.truthy() { z.magf() } else { 0.0 };
    if magz >= 8.0 && !kw.force_series {
        let r = (|| -> R<V> {
            let g = PrecGuard::new();
            add_prec(crate::mpf::precision(&(12 + half_mag(z)?))?);
            let h = |_: &[V]| -> R<Vec<_>> {
                let w = sqrt(&-z)?;
                let jw = V::j() * &w;
                let u = V::one().div(&(4 * &jw))?;
                let c = V::q(1, 2) - b;
                let e = exp(&(2 * &jw))?;
                let hb = vec![b - V::q(1, 2), V::q(3, 2) - b];
                Ok(vec![
                    term(
                        vec![-&jw, e.clone()],
                        vec![c.clone(), V::int(-1)],
                        vec![],
                        vec![],
                        hb.clone(),
                        vec![],
                        -&u,
                    ),
                    term(
                        vec![jw, e],
                        vec![c, V::int(1)],
                        vec![],
                        vec![],
                        hb,
                        vec![],
                        u,
                    ),
                ])
            };
            let v = hypercomb(h, &[], &Kw::force())?;
            let v = gamma(b)?.div(&(2 * sqrt(&V::pi())?))? * v;
            drop(g);
            let v = if b.is_real_type() && z.is_real_type() {
                v.re_()
            } else {
                v
            };
            Ok(v.pos())
        })();
        match r {
            Err(Er::NoConv(_)) => {}
            r => return r,
        }
    }
    hypsum(0, &[*btype], std::slice::from_ref(b), z, kw)
}

/// `ctx._hyp1f1(a_s, b_s, z)`.
fn hyp1f1(a: &Param, b: &Param, z: &V, kw: &Kw) -> R<V> {
    let (a, atype) = a;
    let (b, btype) = b;
    if z.is_zero() {
        return Ok(V::one() + z);
    }
    let magz = z.mag().unwrap();
    // `magz >= 7` is false for a nan magnitude.
    if !z.mag_is_nan() && magz >= 7 && !(a.isint() && a.re().lei(0)) {
        if z.isinf() {
            let s = |x: &V| super::elem::sign(x).map(|v| v.eqi(1));
            if s(a)? && s(b)? && s(z)? {
                return Ok(V::inf());
            }
            return Ok(V::nan() * z);
        }
        let g = PrecGuard::new();
        add_prec(crate::mpf::precision(&magz)?);
        let sector = z.im_().lti(0);
        let h = |p: &[V]| -> R<Vec<_>> {
            let (a, b) = (&p[0], &p[1]);
            let e = if sector {
                expjpi(&fneg_exact(a))?
            } else {
                expjpi(a)?
            };
            let rz = V::one().div(z)?;
            Ok(vec![
                term(
                    vec![e, z.clone()],
                    vec![V::int(1), -a],
                    vec![b.clone()],
                    vec![b - a],
                    vec![a.clone(), 1 + a - b],
                    vec![],
                    -&rz,
                ),
                term(
                    vec![exp(z)?, z.clone()],
                    vec![V::int(1), a - b],
                    vec![b.clone()],
                    vec![a.clone()],
                    vec![b - a, 1 - a],
                    vec![],
                    rz,
                ),
            ])
        };
        match hypercomb(h, &[a.clone(), b.clone()], &Kw::force()) {
            Ok(v) => {
                let v = if a.is_real_type() && b.is_real_type() && z.is_real_type() {
                    v.re_()
                } else {
                    v
                };
                return Ok(v.pos());
            }
            Err(Er::NoConv(_)) => {}
            Err(e) => return Err(e),
        }
        drop(g);
    }
    hypsum(1, &[*atype, *btype], &[a.clone(), b.clone()], z, kw)
}

/// `ctx._hyp2f0(a_s, b_s, z)`.
fn hyp2f0(a_s: &[Param], z: &V, kw: &Kw) -> R<V> {
    let (a, b) = (&a_s[0].0, &a_s[1].0);
    let mut kwb = kw.clone();
    kwb.maxterms = Some(kw.maxterms.unwrap_or(prec()));
    match hypsum_params(a_s, &[], z, &kwb) {
        Err(Er::NoConv(_)) if !kw.force_series => {}
        r => return r,
    }
    let h = |p: &[V]| -> R<Vec<_>> {
        let (a, b) = (&p[0], &p[1]);
        let w = sinpi(b)?;
        let rz = V::int(-1).div(z)?;
        Ok(vec![
            term(
                vec![V::pi(), w.clone(), rz.clone()],
                vec![V::int(1), V::int(-1), a.clone()],
                vec![],
                vec![a - b + 1, b.clone()],
                vec![a.clone()],
                vec![b.clone()],
                rz.clone(),
            ),
            term(
                vec![-V::pi(), w, rz.clone()],
                vec![V::int(1), V::int(-1), 1 + a - b],
                vec![],
                vec![a.clone(), 2 - b],
                vec![a - b + 1],
                vec![2 - b],
                rz,
            ),
        ])
    };
    hypercomb(h, &[a.clone(), 1 + a - b], kw)
}

/// `ctx.hyperu(a, b, z)`.
pub(crate) fn hyperu(a: &V, b: &V, z: &V, kw: &Kw) -> R<V> {
    let (a, atype) = convert_param(a);
    let (b, btype) = convert_param(b);
    let _ = btype;
    let z = z.cv();
    if z.is_zero() {
        if b.re().lei(1) {
            return super::gammaprod::gammaprod(&[1 - &b], &[&a - &b + 1], false);
        }
        return Ok(V::inf() + &z);
    }
    let bb = 1 + &a - &b;
    let (bb, bbtype) = convert_param(&bb);
    let r = (|| -> R<V> {
        let _g = PrecGuard::new();
        add_prec(10);
        let kw2 = Kw {
            maxterms: Some(prec()),
            ..Kw::default()
        };
        let mz = V::int(-1).div(&z)?;
        let v = hypsum(2, &[atype, bbtype], &[a.clone(), bb.clone()], &mz, &kw2)?;
        v.div(&z.pow(&a)?)
    })();
    match r {
        Err(Er::NoConv(_)) => {}
        r => return r,
    }
    let h = |p: &[V]| -> R<Vec<_>> {
        let (a, b) = (&p[0], &p[1]);
        let w = sinpi(b)?;
        Ok(vec![
            term(
                vec![V::pi(), w.clone()],
                vec![V::int(1), V::int(-1)],
                vec![],
                vec![a - b + 1, b.clone()],
                vec![a.clone()],
                vec![b.clone()],
                z.clone(),
            ),
            term(
                vec![-V::pi(), w, z.clone()],
                vec![V::int(1), V::int(-1), 1 - b],
                vec![],
                vec![a.clone(), 2 - b],
                vec![a - b + 1],
                vec![2 - b],
                z.clone(),
            ),
        ])
    };
    hypercomb(h, &[a, b], kw)
}
