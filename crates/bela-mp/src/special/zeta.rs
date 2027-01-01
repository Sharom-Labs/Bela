//! The Riemann and Hurwitz zeta functions `ctx.zeta(s, a)` with
//! `_hurwitz`, `_hurwitz_reflection`, `_hurwitz_em` and `_zetasum`, the
//! Dirichlet eta function `ctx.altzeta`, and `ctx.bernpoly`
//! (`mpmath/functions/zeta.py`, `ctx_base.sum_accurately`).
//!
//! Not ported: the Riemann-Siegel method mpmath switches to for
//! `|Im s| > 500*prec` (`NotImplementedError` here). Derivatives are
//! ported for the Euler-Maclaurin method (one derivative at a time).

use num_traits::ToPrimitive;

use super::ctx::{Er, PrecGuard, R, RND, add_prec, prec, set_prec};
use super::elem::{bernoulli, cospi, fneg_exact, fsum, gamma, ldexp, ln, power};
use super::gammainc::gammainc_v;
use super::hypsum::{Ty, convert_param};
use super::value::V;
use super::wrapped;
use super::zeta_lib::{mpc_zeta, mpc_zetasum, mpc_zetasum_derivative};
use crate::gammazeta::mpf_zeta;
use crate::mpf::{mpf_mul, mpf_sum};

/// `ctx._zeta(s)` / `ctx._altzeta(s)`: the libmp wrappers.
fn zeta_lib(s: &V, alt: bool) -> R<V> {
    let p = prec();
    match s.cv() {
        V::R(x) => Ok(V::R(mpf_zeta(&x, p, RND, alt)?)),
        V::C(z) => Ok(V::C(mpc_zeta(&z, p, RND, alt, false)?)),
        _ => unreachable!(),
    }
}

/// `ctx.zeta(s, a)`.
pub(crate) fn zeta(s: &V, a: &V) -> R<V> {
    zeta_derivative(s, a, 0)
}

/// `ctx.zeta(s, a, derivative=d)`.
pub(crate) fn zeta_derivative(s: &V, a: &V, d: i64) -> R<V> {
    if a.eqi(1) && d == 0 {
        match zeta_lib(s, false) {
            Err(Er::NotImpl) => {}
            r => return r,
        }
    }
    let s = s.cv();
    let p = prec();
    if s.is_zero() && d == 0 {
        return Ok(V::f(0.5) - convert_param(a).0);
    }
    if a.eqi(1) {
        let im = s.im_().abs();
        let re = s.re_().abs();
        if im.abs().gti(500 * p) && (10 * re).lti(p) && d <= 4 {
            // mpmath uses the Riemann-Siegel formula here.
            return Err(Er::NotImpl);
        }
    }
    if s.eqi(1) {
        return Ok(V::inf());
    }
    let abss = s.abs();
    if abss.eq(&V::inf()) {
        if s.re().eq(&V::inf()) {
            return Ok(if d == 0 { V::one() } else { V::zero() });
        }
        return Ok(&s * V::int(0));
    } else if abss.isnan() {
        return V::int(1).div(&s);
    }
    if s.re().gti(2 * p) && a.eqi(1) && d == 0 {
        return Ok(V::one() + power(&V::int(2), &-&s)?);
    }
    Ok(hurwitz(&s, a, d)?.pos())
}

/// `ctx._hurwitz(s, a, d)`.
fn hurwitz(s: &V, a: &V, d: i64) -> R<V> {
    let g = PrecGuard::new();
    let p = g.orig();
    let mut extraprec = 10;
    add_prec(extraprec);
    let (a, atype) = convert_param(a);
    // _hurwitz_reflection raises NotImplementedError for derivatives
    if s.re().lti(0) && d == 0 {
        match hurwitz_reflection(s, &a, atype) {
            Err(Er::NotImpl) => {}
            r => return r,
        }
    }
    loop {
        set_prec(p + extraprec);
        let (t1, t2) = hurwitz_em(s, &a, d, p + 10)?;
        let cancellation = t1.magf() - (&t1 + &t2).magf();
        if cancellation < extraprec as f64 {
            return Ok(&t1 + &t2);
        }
        extraprec = (2 * extraprec).max(((cancellation + 5.0) as i64).min(100 * p));
        if extraprec > 100 * p {
            return Err(Er::NoConv("zeta: too much cancellation"));
        }
    }
}

/// The most terms that are summed one by one to get past the terms
/// beside zero, where `a + k` changes its sign.
pub(crate) const MAX_SHIFT: i64 = 1 << 16;

/// `_hurwitz_reflection(ctx, s, a, d=0, atype)`.
fn hurwitz_reflection(s: &V, a: &V, atype: Ty) -> R<V> {
    let res = s.re();
    let negs = -s;
    if s.isnpint() {
        let n = res.to_i64()?;
        if n <= 0 {
            return bernpoly(1 - n, a)?.div(&V::int(n - 1));
        }
    }
    if !(atype == Ty::Q || atype == Ty::Z) {
        return Err(Er::NotImpl);
    }
    // Each step below moves `a` by 1, and the sum has a term for each part of
    // the denominator.
    if (!a.isnan() && a.abs().gti(MAX_SHIFT))
        || matches!(a, V::Q(_, q) if *q > crate::int::Int::from(MAX_SHIFT))
    {
        return Err(Er::NotImpl);
    }
    let t = 1 - s;
    let mut v = V::int(0);
    let mut shift: i64 = 0;
    let mut b = a.clone();
    while b.re().gti(1) {
        b = &b - 1;
        v = &v - b.pow(&negs)?;
        shift -= 1;
    }
    while b.re().lei(0) {
        v = &v + b.pow(&negs)?;
        b = &b + 1;
        shift += 1;
    }
    let (p, q) = match a {
        V::Q(p, q) => (p.to_i64().unwrap(), q.to_i64().unwrap()),
        _ => (a.to_i64()?, 1),
    };
    let p = p + shift * q;
    if !(1 <= p && p <= q) {
        return Err(Er::NotImpl);
    }
    let _ = p;
    let mut terms = Vec::with_capacity(q as usize);
    for k in 1..=q {
        let c = cospi(&(t.div(&V::int(2))? - 2 * V::int(k) * &b))?;
        let hz = hurwitz(&t, &V::q(k, q), 0)?;
        terms.push(c * hz);
    }
    let mut g = fsum(&terms);
    let den = (2 * V::pi() * q).pow(&t)?;
    g = &g * (2 * gamma(&t)?).div(&den)?;
    Ok(&v + &g)
}

/// `ctx.fdot(zip(U, logs))`: the exact products summed, rounded once.
fn fdot(us: &[V], ls: &[V]) -> V {
    let (mut re, mut im) = (Vec::new(), Vec::new());
    for (u, l) in us.iter().zip(ls) {
        match (u.cv(), l.cv()) {
            (V::R(a), V::R(b)) => re.push(mpf_mul(&a, &b, 0, RND)),
            (V::R(x), V::C(c)) => {
                re.push(mpf_mul(&x, &c.0, 0, RND));
                im.push(mpf_mul(&x, &c.1, 0, RND));
            }
            (V::C(c), V::R(x)) => {
                re.push(mpf_mul(&c.0, &x, 0, RND));
                im.push(mpf_mul(&c.1, &x, 0, RND));
            }
            (u, l) => {
                let (a, b) = (u.mpc(), l.mpc());
                re.push(mpf_mul(&a.0, &b.0, 0, RND));
                re.push(crate::mpf::mpf_neg(&mpf_mul(&a.1, &b.1, 0, RND), 0, RND));
                im.push(mpf_mul(&a.0, &b.1, 0, RND));
                im.push(mpf_mul(&a.1, &b.0, 0, RND));
            }
        }
    }
    let r = mpf_sum(&re, prec(), RND, false);
    if im.is_empty() {
        V::R(r)
    } else {
        V::C((r, mpf_sum(&im, prec(), RND, false)))
    }
}

/// `ctx._zetasum(s, a, n, [d])[0][0]`: `(-1)**d * sum(ln(a+k)**d *
/// (a+k)**(-s), k=0..n)`.
fn zetasum(s: &V, a: &V, n: i64, d: i64) -> R<V> {
    if s.re().abs().lt(&(V::f(0.5) * prec())) && a.isint() && s.is_complex() {
        let z = s.mpc();
        let start = a.to_int()?;
        if d == 0 && start > 0.into() && n > 10 {
            // The optimized sum calls primesieve(a+n), whose Python list
            // has a+n+1 entries. Check that length before narrowing a.
            let length = &start + n + 1;
            if length > crate::int::Int::from(isize::MAX) {
                return Err(crate::mpf::MpError::OverflowMessage(
                    "cannot fit 'int' into an index-sized integer",
                )
                .into());
            }
            if length > crate::int::Int::from(isize::MAX / 8) {
                return Err(crate::mpf::MpError::Memory.into());
            }
        }
        let r = match start.to_i64() {
            Some(a) if d == 0 => mpc_zetasum(&z, a, n, prec()),
            Some(a) => mpc_zetasum_derivative(&z, a, n, d, prec()),
            // The generic power sum below supports arbitrary starting
            // integers even where the fixed-point kernel does not.
            None => Err(Er::NotImpl),
        };
        match r {
            Err(Er::NotImpl) => {}
            r => return r.map(V::C),
        }
    }
    let negs = fneg_exact(s);
    let mut terms = Vec::with_capacity(n.max(0) as usize + 1);
    for k in 0..=n {
        let w = a + k;
        let t = w.pow(&negs)?;
        terms.push(if d == 0 {
            t
        } else {
            ln(&w)?.pow(&V::int(d))? * t
        });
    }
    let x = fsum(&terms);
    Ok(if d == 0 {
        x
    } else if d % 2 == 0 {
        1 * x
    } else {
        -1 * x
    })
}

/// `_hurwitz_em(ctx, s, a, d, prec)`: Euler-Maclaurin summation, as the
/// partial sum and the tail.
fn hurwitz_em(s: &V, a: &V, d: i64, wprec: i64) -> R<(V, V)> {
    let a = a.cv();
    let tol = -wprec;
    let mut m1: i64 = 0;
    let mut m2: i64 = wprec.div_euclid(3);
    let mut n = m2;
    // The expansion holds to the right of zero only. To the left its terms get
    // small as well, and the terms of the sum beside zero would be missing.
    let below = -&a.re_();
    if !below.isnan() && below.gti(MAX_SHIFT) {
        return Err(Er::NotImpl);
    }
    if !below.isnan() && below.gti(0) {
        let below = below.to_int()?.to_i64().ok_or(Er::NotImpl)?;
        m2 += below + 1;
    }
    let mut lsum = V::int(0);
    let s = if s.isint() {
        V::Z(s.re_().to_int()?)
    } else {
        s.clone()
    };
    let s1 = &s - 1;
    loop {
        let l = zetasum(&s, &(m1 + &a), m2 - m1 - 1, d)?;
        lsum = &lsum + &l;
        let m2a = m2 + &a;
        let log_m2a = ln(&m2a)?;
        let log_m2ad = log_m2a.pow(&V::int(d))?;
        let mut logs = vec![log_m2ad.clone()];
        let logr = V::int(1).div(&log_m2a)?;
        let r_m2a = V::int(1).div(&m2a)?;
        let m2as = m2a.pow(&-&s)?;
        let mut tailsum = if d != 0 {
            let g = gammainc_v(&V::int(d + 1), Some(&(&s1 * &log_m2a)), None, false)?;
            g.div(&s1.pow(&V::int(d + 1))?)?
        } else {
            V::int(1).div(&(&s1 * m2a.pow(&s1)?))?
        };
        tailsum = &tailsum + V::f(0.5) * &log_m2ad * &m2as;
        let mut u = vec![V::int(1)];
        let mut r = m2as.clone();
        let mut fact = V::int(2);
        for j in 1..=n {
            let j2 = 2 * j;
            let upds: &[i64] = if j == 1 { &[1] } else { &[j2 - 2, j2 - 1] };
            for &m in upds {
                let dd = m.min(d + 1) as usize;
                if m <= d {
                    let last = logs.last().expect("logs").clone();
                    logs.push(last * &logr);
                }
                let mut un = vec![V::int(0); dd + 1];
                for i in 0..dd {
                    un[i] = (1 - V::int(m) - &s) * &u[i];
                }
                for i in 1..=dd {
                    un[i] = &un[i] + V::int(d - (i as i64 - 1)) * &u[i - 1];
                }
                u = un;
                r = &r * &r_m2a;
            }
            let t = (fdot(&u, &logs) * &r * bernoulli(j2)?).div(&-&fact)?;
            tailsum = &tailsum + &t;
            // The tolerance is absolute for a sum above 1, and relative below:
            // zeta(20, 1000) is about 10**-59.
            let scale = (&lsum + &tailsum)
                .mag()
                .unwrap_or_default()
                .min(crate::exponent::Exponent::ZERO);
            if t.mag().is_none_or(|m| m < scale + tol) {
                let sign = if d % 2 == 0 { 1 } else { -1 };
                return Ok((lsum, sign * tailsum));
            }
            fact = fact * ((j2 + 1) * (j2 + 2));
        }
        m1 = m2;
        m2 *= 2;
        if s.re().lti(0) {
            n += n.div_euclid(2);
        }
    }
}

/// `ctx.sum_accurately(terms)`: sums the terms `f()` yields, raising the
/// precision until there is no cancellation.
pub(crate) fn sum_accurately<F: Fn() -> R<Vec<V>>>(terms: F) -> R<V> {
    let g = PrecGuard::new();
    let p = g.orig();
    let mut extraprec = 10;
    loop {
        set_prec(p + extraprec + 5);
        let mut max_mag = f64::NEG_INFINITY;
        let mut sum_mag = f64::NEG_INFINITY;
        let mut s = V::zero();
        for t in terms()? {
            s = &s + &t;
            if t.truthy() {
                let tm = t.magf();
                if tm > max_mag {
                    max_mag = tm;
                }
                sum_mag = s.magf();
                if sum_mag - tm > prec() as f64 {
                    break;
                }
            }
        }
        let cancellation = max_mag - sum_mag;
        if cancellation.is_nan() || cancellation < extraprec as f64 {
            return Ok(s);
        }
        extraprec += (prec() as f64).min(cancellation) as i64;
    }
}

/// `ctx.bernpoly(n, z)`.
pub(crate) fn bernpoly(n: i64, z: &V) -> R<V> {
    let z = z.cv();
    wrapped(|| {
        if n < 0 {
            return super::ctx::value_err("Bernoulli polynomials only defined for n >= 0");
        }
        if z.eqi(0) || (z.eqi(1) && n > 1) {
            return bernoulli(n);
        }
        if z.eq(&V::f(0.5)) {
            return Ok((ldexp(&V::int(1), 1 - n) - 1) * bernoulli(n)?);
        }
        match n {
            0 => return z.pow(&V::int(0)),
            1 => return Ok(&z - V::f(0.5)),
            2 => return (6 * &z * (&z - 1) + 1).div(&V::int(6)),
            3 => return Ok(&z * (&z * (&z - V::f(1.5)) + V::f(0.5))),
            _ => {}
        }
        if z.isinf() {
            return z.pow(&V::int(n));
        }
        if z.isnan() {
            return Ok(z.clone());
        }
        if z.abs().gti(2) {
            let s = sum_accurately(|| {
                let mut out = Vec::new();
                let mut t = V::one();
                out.push(t.clone());
                let r = V::one().div(&z)?;
                for k in 1..=n {
                    t = (&t * (n + 1 - k)).div(&V::int(k))? * &r;
                    if !(k > 2 && k & 1 == 1) {
                        out.push(&t * bernoulli(k)?);
                    }
                }
                Ok(out)
            })?;
            return Ok(s * z.pow(&V::int(n))?);
        }
        sum_accurately(|| {
            let mut out = vec![bernoulli(n)?];
            let mut t = V::one();
            for k in 1..=n {
                t = (&t * (n + 1 - k)).div(&V::int(k))? * &z;
                let m = n - k;
                if !(m > 2 && m & 1 == 1) {
                    out.push(&t * bernoulli(m)?);
                }
            }
            Ok(out)
        })
    })
}

/// `ctx.altzeta(s)`: the Dirichlet eta function.
pub(crate) fn altzeta(s: &V) -> R<V> {
    match zeta_lib(s, true) {
        Err(Er::NotImpl) => {}
        r => return r,
    }
    // `_altzeta_generic`: -powm1(2, 1-s) * zeta(s).
    let s = s.cv();
    wrapped(|| {
        if s.eqi(1) {
            return Ok(V::ln2() + V::int(0) * &s);
        }
        Ok(-powm1(&V::int(2), &(1 - &s))? * zeta(&s, &V::int(1))?)
    })
}

/// `ctx.powm1(x, y)`: `x**y - 1`.
fn powm1(x: &V, y: &V) -> R<V> {
    let (x, y) = (x.cv(), y.cv());
    wrapped(|| {
        let w = x.pow(&y)? - V::one();
        if w.mag().is_some_and(|m| m > -8) {
            return Ok(w);
        }
        if w.is_zero() {
            let unit = [V::int(1), V::int(-1), V::cf(0.0, 1.0), V::cf(0.0, -1.0)];
            if y.is_zero() || (unit.iter().any(|u| x.eq(u)) && y.isint()) {
                return Ok(w);
            }
        }
        let lnx = ln(&x)?;
        let my = y.magf();
        if my + lnx.magf() < -(prec() as f64) {
            let ly = &lnx * &y;
            return Ok(&ly + ly.pow(&V::int(2))?.div(&V::int(2))?);
        }
        sum_accurately(|| Ok(vec![x.pow(&y)?, V::int(-1)]))
    })
}
