//! The Bessel functions of `mpmath/functions/bessel.py`: `besselj`,
//! `besseli` (`defun`), `bessely`, `besselk`, `hankel1` and `hankel2`
//! (`defun_wrapped`), without derivatives. The Airy functions are in
//! [`airy`], the zeros of `J_v` in [`zeros`].
//!
//! Infinite or nan arguments raise where mpmath raises (a `TypeError` or
//! `ValueError` deep inside its arithmetic); `besseli(n, nan)` is nan.

mod airy;
mod jn;
mod zeros;

pub(crate) use airy::{airyai, airybi};
pub(crate) use zeros::besseljzero;

use super::ctx::{Kw, PrecGuard, R, RND, add_prec, prec, set_prec, value_err};
use super::elem::{exp, fmul, fneg_exact};
use super::elem_extra::cospi_sinpi;
use super::hypercomb::{hypercomb, term};
use super::value::V;
use super::wrapped;

/// `ctx.mag(z)` for multiplication precision. Infinite arguments produce
/// nonfinite products before rounding, then reach hypergeometric evaluation;
/// only NaN makes besselj's adaptive working precision invalid.
fn multiplication_mag(z: &V) -> R<i64> {
    let m = z.magf();
    if !m.is_nan() {
        Ok(m as i64)
    } else {
        value_err("cannot convert inf or nan to int")
    }
}

/// `ctx.besselj(n, z)`.
pub(crate) fn besselj(n: &V, z: &V) -> R<V> {
    let (n, n_isint) = match n {
        V::Z(_) => (n.clone(), true),
        _ => {
            let n = n.cv();
            if n.isint() {
                (V::Z(n.re_().to_int()?), true)
            } else {
                (n, false)
            }
        }
    };
    if n_isint && n.lti(0) {
        return Ok(V::int(-1).pow(&n)? * besselj(&-&n, z)?);
    }
    let z = z.cv();
    let m = z.magf();
    if n_isint && m.abs() < 10.0 && n.lti(20) {
        let k = n.to_i64()?;
        return Ok(match &z {
            V::R(x) => V::R(jn::mpf_besseljn(k, x, prec(), RND)),
            V::C(c) => V::C(jn::mpc_besseljn(k, c, prec(), RND)),
            _ => unreachable!(),
        });
    }
    let v = if z.is_zero() {
        if n.is_zero() {
            V::one() + &n + &z
        } else if n.re().gti(0) {
            &n * &z
        } else {
            V::inf() + &z + &n
        }
    } else {
        let m = multiplication_mag(&z)?;
        let _g = PrecGuard::new();
        add_prec(m.saturating_abs().saturating_mul(3).min(prec()));
        let w = fmul(&z, &V::f(0.5), 0);
        let h = |p: &[V]| {
            let r = fneg_exact(&fmul(&w, &w, prec().saturating_add(m).max(0)));
            let n = &p[0];
            Ok(vec![term(
                vec![w.clone()],
                vec![n.clone()],
                vec![],
                vec![n + 1],
                vec![],
                vec![n + 1],
                r,
            )])
        };
        hypercomb(h, &[n], &Kw::default())?
    };
    Ok(v.pos())
}

/// `ctx.besseli(n, z)`.
pub(crate) fn besseli(n: &V, z: &V) -> R<V> {
    let n = n.cv();
    let z = z.cv();
    if z.is_zero() {
        let nz = &n + &z;
        if n.is_zero() {
            return Ok(1 + nz);
        }
        if n.isint() {
            return Ok(V::int(0) * nz);
        }
        let r = n.re();
        return Ok(if r.eqi(0) {
            V::nan() * nz
        } else if r.gti(0) {
            V::int(0) * nz
        } else {
            V::inf() + nz
        });
    }
    // A nan argument sums to nan (its magnitude is a float nan, which
    // only drops the working precision), but the series' parameter n + 1
    // is converted first: an infinite or nan order raises.
    if z.isnan() && z.is_real_type() {
        if super::hypsum::convert_param(&(&n + 1)).1 == super::hypsum::Ty::U {
            return value_err("");
        }
        return Ok(V::nan());
    }
    let m = multiplication_mag(&z)?;
    let h = |p: &[V]| {
        let n = &p[0];
        let w = fmul(&z, &V::f(0.5), 0);
        let r = fmul(&w, &w, prec().saturating_add(m).max(0));
        Ok(vec![term(
            vec![w],
            vec![n.clone()],
            vec![],
            vec![n + 1],
            vec![],
            vec![n + 1],
            r,
        )])
    };
    hypercomb(h, &[n], &Kw::default())
}

/// `ctx.floor(x)` as a Python `int`.
fn floor_int(x: &V) -> R<crate::int::Int> {
    let f = crate::mpf::mpf_floor(&x.re().mpf().expect("real"), prec(), RND);
    V::R(f).to_int()
}

/// The body of `ctx.bessely(n, z)` (inside `defun_wrapped`).
fn bessely_(n: &V, z: &V) -> R<V> {
    if z.is_zero() {
        let nz = n + z;
        if n.is_zero() {
            return Ok(V::ninf() + nz);
        }
        if n.im().truthy() {
            return Ok(V::nan() * nz);
        }
        let r = n.re();
        let q = n + V::f(0.5);
        if q.isint() {
            return Ok(if n.gti(0) {
                V::ninf() + nz
            } else {
                V::int(0) * nz
            });
        }
        // Python short-circuits this conversion when r < 0 is false,
        // including NaN and positive infinity. Do not eagerly floor q.
        return Ok(
            if r.lti(0) && num_integer::Integer::is_odd(&floor_int(&q)?) {
                V::inf() + nz
            } else {
                V::ninf() + nz
            },
        );
    }
    add_prec(10);
    let mut n = n.clone();
    let (_, d) = n.nint_distance()?;
    match d {
        Some(d) if d >= -prec() => {
            if d < 0 {
                add_prec(crate::mpf::precision(&-d)?);
            }
        }
        _ => {
            let h = V::eps().pos();
            set_prec(prec() * 2);
            n = &n + &h;
        }
    }
    let (cos, sin) = cospi_sinpi(&n)?;
    (besselj(&n, z)? * &cos - besselj(&-&n, z)?).div(&sin)
}

/// `ctx.bessely(n, z)`.
pub(crate) fn bessely(n: &V, z: &V) -> R<V> {
    let (n, z) = (n.cv(), z.cv());
    wrapped(|| bessely_(&n, &z))
}

/// The body of `ctx.besselk(n, z)` (inside `defun_wrapped`).
fn besselk_(n: &V, z: &V) -> R<V> {
    if z.is_zero() {
        return Ok(V::inf());
    }
    let m = z.magf();
    if m < 1.0 {
        let h = |p: &[V]| {
            let n = &p[0];
            let r = z.div(&V::int(2))?.pow(&V::int(2))?;
            let w = vec![z.clone(), V::int(2)];
            Ok(vec![
                term(
                    w.clone(),
                    vec![-n, n - 1],
                    vec![n.clone()],
                    vec![],
                    vec![],
                    vec![1 - n],
                    r.clone(),
                ),
                term(
                    w,
                    vec![n.clone(), -n - 1],
                    vec![-n],
                    vec![],
                    vec![],
                    vec![1 + n],
                    r,
                ),
            ])
        };
        return hypercomb(h, std::slice::from_ref(n), &Kw::default());
    }
    if !m.is_finite() {
        return value_err("besselk of a nonfinite argument");
    }
    add_prec(m as i64);
    let h = |p: &[V]| {
        let n = &p[0];
        let w = vec![V::pi().div(&V::int(2))?, z.clone(), exp(&-z)?];
        let c = vec![V::f(0.5), V::f(-0.5), V::int(1)];
        let a = vec![n + V::f(0.5), V::f(0.5) - n];
        let r = V::int(-1).div(&(2 * z))?;
        Ok(vec![term(w, c, vec![], vec![], a, vec![], r)])
    };
    hypercomb(h, std::slice::from_ref(n), &Kw::default())
}

/// `ctx.besselk(n, z)`.
pub(crate) fn besselk(n: &V, z: &V) -> R<V> {
    let (n, z) = (n.cv(), z.cv());
    wrapped(|| besselk_(&n, &z))
}

/// `ctx.hankel1(n, z)` (`kind = 1`) or `ctx.hankel2(n, z)` (`kind = 2`).
pub(crate) fn hankel(kind: u8, n: &V, z: &V) -> R<V> {
    let (n, z) = (n.cv(), z.cv());
    wrapped(|| {
        let j = besselj(&n, &z)?;
        let jy = V::j() * bessely(&n, &z)?;
        Ok(if kind == 1 { j + jy } else { j - jy })
    })
}

#[cfg(test)]
mod huge_order_tests;

#[cfg(test)]
mod zero_argument_short_circuit_tests;
