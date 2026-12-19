//! `ei`, `e1`, `expint`, `li`, `ci`, `si`, `chi` and `shi` as mpmath's
//! context defines them (`ctx_mp.py` wrappers of the libmp functions, and
//! `mpmath/functions/expintegrals.py`).

use super::ctx::{Er, Kw, R, RND, prec};
use super::elem::{exp, fmul, fneg_exact, ln, wrap};
use super::expint_lib::*;
use super::gammainc::gammainc_v;
use super::hyper::hyper;
use super::trigint_lib::*;
use super::value::V;
use super::wrapped;
use crate::mpf::{MpResult, Mpf, Rnd};

fn ei_f(x: &Mpf, p: i64, r: Rnd) -> MpResult<Mpf> {
    mpf_ei(x, p, r, false)
}
fn ei_c(z: &crate::mpc::Mpc, p: i64, r: Rnd) -> MpResult<crate::mpc::Mpc> {
    mpc_ei(z, p, r, false)
}

/// `ctx.ei(z)`.
pub(crate) fn ei(z: &V) -> R<V> {
    wrap(z, ei_f, ei_c)
}

/// `ctx.e1(z)`.
pub(crate) fn e1(z: &V) -> R<V> {
    wrap(z, mpf_e1, mpc_e1)
}

/// `ctx._ci(z)` / `ctx._si(z)`: the libmp wrappers, which may raise
/// `NotImplementedError` for complex arguments.
fn ci_si_lib(z: &V, si: bool) -> R<V> {
    let p = prec();
    match z.cv() {
        V::R(x) => {
            let r = if si {
                mpf_si(&x, p, RND)
            } else {
                mpf_ci(&x, p, RND)
            };
            match r {
                Ok(v) => Ok(V::R(v)),
                Err(crate::mpf::MpError::ComplexResult) => {
                    let w = (x, Mpf::zero());
                    Ok(V::C(if si {
                        mpc_si(&w, p, RND)?
                    } else {
                        mpc_ci(&w, p, RND)?
                    }))
                }
                Err(e) => Err(e.into()),
            }
        }
        V::C(w) => Ok(V::C(if si {
            mpc_si(&w, p, RND)?
        } else {
            mpc_ci(&w, p, RND)?
        })),
        _ => unreachable!(),
    }
}

/// `jz = j*z` and `-jz`, exactly.
fn jz_pair(z: &V) -> (V, V) {
    let jz = fmul(&V::j(), z, 0);
    let njz = fneg_exact(&jz);
    (jz, njz)
}

/// `ctx.ci(z)`.
pub(crate) fn ci(z: &V) -> R<V> {
    match ci_si_lib(z, false) {
        Err(Er::NotImpl) => {}
        r => return r,
    }
    let z = z.cv();
    wrapped(|| {
        if z.isinf() {
            if z.eq(&V::inf()) {
                return Ok(V::zero());
            }
            if z.eq(&V::ninf()) {
                return Ok(V::pi() * V::cf(0.0, 1.0));
            }
        }
        let (jz, njz) = jz_pair(&z);
        let mut v = V::f(0.5) * (ei(&jz)? + ei(&njz)?);
        let (zr, zi) = (z.re_(), z.im_());
        if zr.eqi(0) {
            if zi.gti(0) {
                v = v + V::pi() * V::cf(0.0, 0.5);
            }
            if zi.lti(0) {
                v = v - V::pi() * V::cf(0.0, 0.5);
            }
        }
        if zr.lti(0) {
            if zi.gei(0) {
                v = v + V::pi() * V::cf(0.0, 1.0);
            }
            if zi.lti(0) {
                v = v - V::pi() * V::cf(0.0, 1.0);
            }
        }
        if z.is_real_type() && zr.gti(0) {
            v = v.re_();
        }
        Ok(v)
    })
}

/// `ctx.si(z)`.
pub(crate) fn si(z: &V) -> R<V> {
    match ci_si_lib(z, true) {
        Err(Er::NotImpl) => {}
        r => return r,
    }
    let z = z.cv();
    wrapped(|| {
        if z.isinf() {
            if z.eq(&V::inf()) {
                return Ok(V::f(0.5) * V::pi());
            }
            if z.eq(&V::ninf()) {
                return Ok(V::f(-0.5) * V::pi());
            }
        }
        if z.mag().is_some_and(|m| m >= -1) {
            let (jz, njz) = jz_pair(&z);
            let mut v = V::cf(0.0, -0.5) * (ei(&jz)? - ei(&njz)?);
            let zr = z.re_();
            if zr.gti(0) {
                v = v - V::f(0.5) * V::pi();
            }
            if zr.lti(0) {
                v = v + V::f(0.5) * V::pi();
            }
            if z.is_real_type() {
                v = v.re_();
            }
            return Ok(v);
        }
        let w = V::f(-0.25) * &z * &z;
        Ok(&z * hyper(&[V::q(1, 2)], &[V::q(3, 2), V::q(3, 2)], &w, &Kw::default())?)
    })
}

/// `ctx.chi(z)`.
pub(crate) fn chi(z: &V) -> R<V> {
    let z = z.cv();
    wrapped(|| {
        let nz = fneg_exact(&z);
        let mut v = V::f(0.5) * (ei(&z)? + ei(&nz)?);
        let (zr, zi) = (z.re_(), z.im_());
        if zi.gti(0) {
            v = v + V::pi() * V::cf(0.0, 0.5);
        } else if zi.lti(0) {
            v = v - V::pi() * V::cf(0.0, 0.5);
        } else if zr.lti(0) {
            v = v + V::pi() * V::cf(0.0, 1.0);
        }
        Ok(v)
    })
}

/// `ctx.shi(z)`.
pub(crate) fn shi(z: &V) -> R<V> {
    let z = z.cv();
    wrapped(|| {
        // ctx.mag(nan) is an mpf NaN, so this comparison is false and
        // shi proceeds to 1F2 (whose magnitude floor division raises).
        if z.magf() >= -1.0 {
            let nz = fneg_exact(&z);
            let mut v = V::f(0.5) * (ei(&z)? - ei(&nz)?);
            let zi = z.im_();
            if zi.gti(0) {
                v = v - V::cf(0.0, 0.5) * V::pi();
            }
            if zi.lti(0) {
                v = v + V::cf(0.0, 0.5) * V::pi();
            }
            return Ok(v);
        }
        let w = V::f(0.25) * &z * &z;
        Ok(&z * hyper(&[V::q(1, 2)], &[V::q(3, 2), V::q(3, 2)], &w, &Kw::default())?)
    })
}

/// `ctx._expint_int(n, z)`.
fn expint_int(n: &V, z: &V) -> R<V> {
    let n = n.to_i64()?;
    if n == 1 {
        return e1(z);
    }
    let V::R(x) = z else {
        return Err(Er::NotImpl);
    };
    let (re, im) = mpf_expint(n, x, prec(), RND, false)?;
    Ok(match im {
        None => V::R(re),
        Some(im) => V::C((re, im)),
    })
}

/// `ctx.expint(n, z)`.
pub(crate) fn expint(n: &V, z: &V) -> R<V> {
    let (n, z) = (n.cv(), z.cv());
    wrapped(|| {
        if n.isint() && z.is_real_type() {
            match expint_int(&n, &z) {
                Err(Er::NotImpl) => {}
                r => return r,
            }
        }
        if n.isnan() || z.isnan() {
            return Ok(&z * &n);
        }
        if z.eq(&V::inf()) {
            return V::int(1).div(&z);
        }
        if z.eqi(0) {
            if n.re().lei(1) {
                return Ok(if z.is_complex() {
                    V::C((Mpf::inf(), Mpf::zero()))
                } else {
                    V::inf()
                });
            }
            return V::one().div(&(&n - 1));
        }
        if n.eqi(0) {
            return exp(&-&z)?.div(&z);
        }
        if n.eqi(-1) {
            return (exp(&-&z)? * (&z + 1)).div(&z.pow(&V::int(2))?);
        }
        Ok(z.pow(&(&n - 1))? * gammainc_v(&(1 - &n), Some(&z), None, false)?)
    })
}

/// `ctx.li(z, offset)`.
pub(crate) fn li(z: &V, offset: bool) -> R<V> {
    let z = z.cv();
    wrapped(|| {
        if offset {
            if z.eqi(2) {
                return Ok(V::zero());
            }
            return Ok(ei(&ln(&z)?)? - ei(&V::ln2())?);
        }
        if z.is_zero() {
            return Ok(z.clone());
        }
        if z.eqi(1) {
            return Ok(V::ninf());
        }
        ei(&ln(&z)?)
    })
}
