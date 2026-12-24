//! The generalized incomplete gamma function `ctx.gammainc(z, a, b,
//! regularized)` of `mpmath/functions/expintegrals.py`, with its lower,
//! upper and two-sided cases (`_lower_gamma`, `_upper_gamma`, `_gamma3`)
//! and the integer fast path through `mpf_expint`.

use super::ctx::{Er, Kw, PrecGuard, R, RND, add_prec, prec};
use super::elem::{exp, fneg_exact, gamma};
use super::expint::e1;
use super::expint_lib::mpf_expint;
use super::hypercomb::{hypercomb, term};
use super::value::V;
use crate::mpf::{MpError, Mpf};

/// `ctx.gammainc(z, a, b, regularized)`; `None` bounds are mpmath's
/// defaults (`a = 0`, `b = inf`).
pub(crate) fn gammainc_v(z: &V, a: Option<&V>, b: Option<&V>, regularized: bool) -> R<V> {
    let z = z.cv();
    let a = a.map_or(V::zero(), V::cv);
    let lower_modified = !a.eq(&V::zero());
    let b = b.map_or(V::inf(), V::cv);
    let upper_modified = !b.eq(&V::inf());
    if !(upper_modified || lower_modified) {
        if regularized {
            let r = z.re();
            if r.lti(0) {
                return Ok(V::inf());
            } else if r.gti(0) {
                return Ok(V::one());
            }
            return Ok(V::nan());
        }
        return gamma(&z);
    }
    if a.eq(&b) {
        return Ok(V::zero());
    }
    if !lower_modified && !b.isinf() {
        // Also from 0 to the left, where mpmath goes through the upper
        // function and back without end.
        return lower_gamma(&z, &b, regularized);
    }
    if a.re().gt(&b.re()) {
        return Ok(-gammainc_v(&z, Some(&b), Some(&a), regularized)?);
    }
    if upper_modified && lower_modified {
        Ok(gamma3(&z, &a, &b, regularized)?.pos())
    } else if lower_modified {
        upper_gamma(&z, &a, regularized)
    } else {
        lower_gamma(&z, &b, regularized)
    }
}

/// `type(z)(x)`.
fn like(z: &V, x: Mpf) -> V {
    if z.is_complex() {
        V::C((x, Mpf::zero()))
    } else {
        V::R(x)
    }
}

/// `ctx._lower_gamma(z, b, regularized)`.
fn lower_gamma(z: &V, b: &V, regularized: bool) -> R<V> {
    if z.isnpint() {
        return Ok(like(z, Mpf::inf()));
    }
    let g: Vec<V> = if regularized { vec![z.clone()] } else { vec![] };
    let negb = fneg_exact(b);
    let h = |p: &[V]| -> R<Vec<_>> {
        let z = &p[0];
        Ok(vec![term(
            vec![exp(&negb)?, b.clone(), z.clone()],
            vec![V::int(1), z.clone(), V::int(-1)],
            vec![],
            g.clone(),
            vec![V::int(1)],
            vec![1 + z],
            b.clone(),
        )])
    };
    hypercomb(h, std::slice::from_ref(z), &Kw::default())
}

/// `ctx._gamma_upper_int(n, z)`.
fn gamma_upper_int(n: &V, z: &V) -> R<V> {
    let n = n.re_().to_i64()?;
    if n == 0 {
        return e1(z);
    }
    let V::R(x) = z else {
        return Err(Er::NotImpl);
    };
    let (re, im) = mpf_expint(n, x, prec(), RND, true)?;
    Ok(match im {
        None => V::R(re),
        Some(im) => V::C((re, im)),
    })
}

/// `ctx._upper_gamma(z, a, regularized)`.
fn upper_gamma(z: &V, a: &V, regularized: bool) -> R<V> {
    if z.isint() {
        let r = if regularized {
            if z.isnpint() {
                return Ok(like(z, Mpf::zero()));
            }
            let _g = PrecGuard::new();
            add_prec(10);
            gamma_upper_int(z, a).and_then(|v| v.div(&gamma(z)?))
        } else {
            gamma_upper_int(z, a)
        };
        match r {
            Err(Er::NotImpl) => {}
            r => return r,
        }
    }
    if z.eqi(2) && a.eqi(-1) {
        return Ok((z + a) * V::int(0));
    }
    if z.eqi(3) && (a.eq(&V::cf(-1.0, -1.0)) || a.eq(&V::cf(-1.0, 1.0))) {
        return Ok((z + a) * V::int(0));
    }
    let nega = fneg_exact(a);
    let g: Vec<V> = if regularized { vec![z.clone()] } else { vec![] };
    let h = |p: &[V]| -> R<Vec<_>> {
        let r = &p[0] - 1;
        Ok(vec![term(
            vec![exp(&nega)?, a.clone()],
            vec![V::int(1), r.clone()],
            vec![],
            g.clone(),
            vec![V::int(1), -&r],
            vec![],
            V::int(1).div(&nega)?,
        )])
    };
    match hypercomb(h, std::slice::from_ref(z), &Kw::force()) {
        Err(Er::NoConv(_)) => {}
        r => return r,
    }
    let h = |p: &[V]| -> R<Vec<_>> {
        let z = &p[0];
        Ok(vec![
            term(
                vec![],
                vec![V::int(1), z - 1],
                vec![z.clone()],
                g.clone(),
                vec![],
                vec![],
                V::int(0),
            ),
            term(
                vec![-exp(&nega)?, a.clone(), z.clone()],
                vec![V::int(1), z.clone(), V::int(-1)],
                vec![],
                g.clone(),
                vec![V::int(1)],
                vec![1 + z],
                a.clone(),
            ),
        ])
    };
    hypercomb(h, std::slice::from_ref(z), &Kw::default())
}

thread_local! {
    static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A bound on the nesting of `_gamma3`.
struct Depth;

impl Depth {
    fn enter() -> R<Depth> {
        let d = DEPTH.with(|d| d.get());
        if d >= 40 {
            return Err(Er::Mp(MpError::Value("RecursionError")));
        }
        DEPTH.with(|c| c.set(d + 1));
        Ok(Depth)
    }
}

impl Drop for Depth {
    fn drop(&mut self) {
        DEPTH.with(|c| c.set(c.get() - 1));
    }
}

/// `ctx._gamma3(z, a, b, regularized)`.
fn gamma3(z: &V, a: &V, b: &V, regularized: bool) -> R<V> {
    let pole = z.isnpint();
    if regularized && pole {
        return Ok(V::zero());
    }
    // mpmath can recurse here without bound (e.g. a lower bound below
    // zero); it ends in Python's RecursionError.
    let _depth = Depth::enter()?;
    let _g = PrecGuard::new();
    add_prec(15);
    let t1 = gammainc_v(z, Some(a), None, regularized)?;
    let t2 = gammainc_v(z, Some(b), None, regularized)?;
    let r = &t1 - &t2;
    if r.magf() - t1.magf().max(t2.magf()) > -10.0 {
        return Ok(r);
    }
    if !pole {
        let t1 = gammainc_v(z, Some(&V::int(0)), Some(b), regularized)?;
        let t2 = gammainc_v(z, Some(&V::int(0)), Some(a), regularized)?;
        return Ok(&t1 - &t2);
    }
    Err(Er::NotImpl)
}
