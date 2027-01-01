//! The polylogarithm `ctx.polylog(s, z)`, the Lerch transcendent
//! `ctx.lerchphi(z, s, a)` and the Stieltjes constants
//! `ctx.stieltjes(n, a)` (`mpmath/functions/zeta.py`).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::ctx::{Er, Kw, PrecGuard, R, RND, go_on, prec, set_prec, value_err};
use super::elem::{bernoulli, exp, fac, fadd, fneg_exact, gamma, harmonic, ln, sin, wrap};
use super::gammainc::gammainc_v;
use super::hyper::hyper;
use super::value::V;
use super::wrapped;
use super::zeta::{altzeta, bernpoly, sum_accurately, zeta};
use crate::elefun::mpf_atan;
use crate::mpc::{Mpc, mpc_atan};
use crate::mpf::{MpResult, Mpf, Rnd};
use crate::quadrature::{QVal, quadts};

/// Count one term of a series as work; an error once the work is used up.
/// Near the unit circle a series can need millions of terms.
fn count_term() -> R<()> {
    go_on()?;
    bela_par::work::charge_with(|| 4 * (1 + (prec() / 256).unsigned_abs() as usize));
    Ok(())
}

/// The size of the largest term of a sum: what the sum loses is its distance
/// from there.
struct Largest(f64);
impl Largest {
    fn add(&mut self, term: &V) {
        if !term.is_zero() {
            self.0 = self.0.max(term.magf());
        }
    }
}

/// Bits beyond the working precision with which a sum starts.
const GUARD: i64 = 10;
/// A sum that needs more than these is taken as it is.
const MOST_GUARD: i64 = 1 << 16;

/// `sum(..)`, again with more bits as long as terms that cancel cost a part of
/// the result more bits than it has to spare.
fn without_loss(sum: impl Fn(&mut Largest) -> R<V>) -> R<V> {
    let target = prec();
    let _guard = PrecGuard::new();
    let mut extra = GUARD;
    loop {
        set_prec(target + extra);
        let mut largest = Largest(f64::NEG_INFINITY);
        let value = sum(&mut largest)?;
        let loss = |part: &V| (largest.0 - part.magf()).ceil();
        let (whole, parts) = match value.cv() {
            V::C((re, im)) => {
                let (re, im) = (loss(&V::R(re)), loss(&V::R(im)));
                (re.min(im), re.max(im))
            }
            real => (loss(&real), loss(&real)),
        };
        // A part that stays as small as the rounding is 0.
        let rounding = extra >= target && parts > (extra + target / 2) as f64;
        let needed = if rounding { whole } else { parts };
        if !needed.is_finite() || needed <= (extra - GUARD / 2) as f64 || extra > MOST_GUARD {
            return Ok(value);
        }
        extra = (needed as i64 + GUARD).max(2 * extra);
    }
}

/// `polylog_series(ctx, s, z)`.
fn polylog_series(s: &V, z: &V, largest: &mut Largest) -> R<V> {
    let tol = V::eps().pos();
    let mut l = V::zero();
    let mut k: i64 = 1;
    let mut zk = z.clone();
    loop {
        count_term()?;
        let term = zk.div(&V::int(k).pow(s)?)?;
        largest.add(&term);
        l = &l + &term;
        if term.abs().lt(&tol) {
            return Ok(l);
        }
        zk = &zk * z;
        k += 1;
    }
}

/// Arguments with `mag(z)` below this go to [`lerch_series`]: mpmath's
/// Lerch integral representation cancels there (at 53 bits it is wrong in
/// the 14th digit from `|z| ~ 2**-24`, and for negative `z` it grows a
/// spurious imaginary part), and `polylog_series`, with its absolute
/// tolerance, drops the `2**-s*z**2` term of `Li_s(z)` for very negative `s`.
const TINY_MAG: f64 = -8.0;

/// The defining series `sum(z**k*(a + k)**-s, k >= 0)` of the Lerch
/// transcendent, for `|z| < 1/2` and `re(a) >= 1` (so every
/// `a + k` lies in the right half plane, where the principal power is the
/// one in the definition). It stops relative to the sum, once the terms
/// also fall by at least half per step: past that point the term ratio
/// `|z|*|1 + 1/(a + k)|**-re(s)` only moves toward `|z|`, so the tail is
/// below the last term. `None` past an iteration cap (enormous `-re(s)`).
fn lerch_series(z: &V, s: &V, a: &V) -> R<Option<V>> {
    let tol = V::eps();
    let mut sum = a.pow(&-s)?;
    let mut prev = sum.abs();
    let mut zk = V::one();
    for k in 1..=100 * prec() + 10_000 {
        zk = &zk * z;
        let term = zk.div(&(a + k).pow(s)?)?;
        sum = &sum + &term;
        let t = term.abs();
        if t.le(&(&tol * sum.abs())) && (2 * t.clone()).le(&prev) {
            return Ok(Some(sum));
        }
        prev = t;
    }
    Ok(None)
}

/// `2j*pi`.
fn twopij() -> V {
    V::cf(0.0, 2.0) * V::pi()
}

/// `polylog_continuation(ctx, n, z)`.
fn polylog_continuation(n: i64, z: &V, largest: &mut Largest) -> R<V> {
    if n < 0 {
        return Ok(z * V::int(0));
    }
    let tpj = twopij();
    let c = (-tpj.pow(&V::int(n))?).div(&fac(&V::int(n))?)?;
    let mut a = c * bernpoly(n, &ln(z)?.div(&tpj)?)?;
    largest.add(&a);
    if z.is_real_type() && z.lti(0) {
        a = a.re_();
    }
    if z.im_().lti(0) || (z.im_().eqi(0) && z.re_().gei(1)) {
        let t = (&tpj * ln(z)?.pow(&V::int(n - 1))?).div(&fac(&V::int(n - 1))?)?;
        largest.add(&t);
        a = a - t;
    }
    Ok(a)
}

/// `polylog_unitcircle(ctx, n, z)`.
fn polylog_unitcircle(n: i64, z: &V, largest: &mut Largest) -> R<V> {
    let tol = V::eps().pos();
    let mut l;
    if n > 1 {
        l = V::zero();
        let logz = ln(z)?;
        let mut logmz = V::one();
        let mut m: i64 = 0;
        loop {
            count_term()?;
            if n - m != 1 {
                let term = (zeta(&V::int(n - m), &V::int(1))? * &logmz).div(&fac(&V::int(m))?)?;
                if term.truthy() && term.abs().lt(&tol) {
                    break;
                }
                largest.add(&term);
                l = &l + &term;
            }
            logmz = &logmz * &logz;
            m += 1;
        }
        let lz = ln(z)?;
        let c = lz.pow(&V::int(n - 1))?.div(&fac(&V::int(n - 1))?)?;
        let term = c * (harmonic(&V::int(n - 1))? - ln(&-ln(z)?)?);
        largest.add(&term);
        l = &l + term;
    } else if n < 1 {
        l = fac(&V::int(-n))? * (-ln(z)?).pow(&V::int(n - 1))?;
        largest.add(&l);
        let logz = ln(z)?;
        let mut logkz = V::one();
        let mut k: i64 = 0;
        loop {
            count_term()?;
            let b = bernoulli(k - n + 1)?;
            if b.truthy() {
                let term = (&b * &logkz).div(&(fac(&V::int(k))? * (k - n + 1)))?;
                if term.abs().lt(&tol) {
                    break;
                }
                largest.add(&term);
                l = &l - &term;
            }
            logkz = &logkz * &logz;
            k += 1;
        }
    } else {
        return value_err("polylog_unitcircle");
    }
    if z.is_real_type() && z.lti(0) {
        l = l.re_();
    }
    Ok(l)
}

/// `polylog_general(ctx, s, z)`.
fn polylog_general(s: &V, z: &V, largest: &mut Largest) -> R<V> {
    let _workspace = super::zeta_lib::ZetaWorkspace::new();
    let mut v = V::zero();
    let u = ln(z)?;
    // The series below takes a zeta value for each term, and each is smaller
    // by abs(u)/(2*pi) only.
    let negative = z.is_real_type() && z.lti(0);
    if negative || !u.abs().lti(2) {
        let j = V::j();
        let v = 1 - s;
        let y = ln(&-z)?.div(&(2 * V::pi() * &j))?;
        let t1 = j.pow(&v)? * zeta(&v, &(V::f(0.5) + &y))?;
        let t2 = j.pow(&-&v)? * zeta(&v, &(V::f(0.5) - &y))?;
        let factor = gamma(&v)?.div(&(2 * V::pi()).pow(&v)?)?;
        let (t1, t2) = (t1 * &factor, t2 * &factor);
        largest.add(&t1);
        largest.add(&t2);
        let value = t1 + t2;
        // The two terms are conjugate for real arguments.
        let real = negative && s.is_real_type();
        return Ok(if real { value.re_() } else { value });
    }
    let mut t = V::int(1);
    let mut k: i64 = 0;
    loop {
        count_term()?;
        let term = zeta(&(s - k), &V::int(1))? * &t;
        if term.abs().lt(&V::eps()) {
            break;
        }
        largest.add(&term);
        v = &v + &term;
        k += 1;
        t = &t * &u;
        t = t.div(&V::int(k))?;
    }
    let singular = gamma(&(1 - s))? * (-&u).pow(&(s - 1))?;
    largest.add(&singular);
    Ok(singular + v)
}

/// `Li_1(z) = -log(1 - z)`, accurate to the working precision relative
/// to the result for every `z`. mpmath (and so SymPy) rounds `1 - z` to
/// the working precision first, which loses every digit of `z` below it:
/// `polylog(1, 1e-20)` came out as `2**-67`. Here `1 - z` is rounded with
/// as many extra bits as `z` is small, and below the working precision
/// `z + z**2/2` (relative error under `|z|**2`) is used instead.
fn neg_log1m(z: &V) -> R<V> {
    let p = prec();
    let m = z.magf();
    if m < -(p as f64) {
        return Ok(z + V::f(0.5) * z.pow(&V::int(2))?);
    }
    let wp = p + 10 + (-m).max(0.0) as i64;
    Ok(-ln(&fadd(&V::one(), &fneg_exact(z), wp))?)
}

/// `ctx.polylog(s, z)`.
pub(crate) fn polylog(s: &V, z: &V) -> R<V> {
    let (s, z) = (s.cv(), z.cv());
    wrapped(|| {
        if z.eqi(1) {
            return zeta(&s, &V::int(1));
        }
        if z.eqi(-1) {
            return Ok(-altzeta(&s)?);
        }
        if s.eqi(0) {
            return z.div(&(1 - &z));
        }
        if s.eqi(1) {
            return neg_log1m(&z);
        }
        if s.eqi(-1) {
            return z.div(&(1 - &z).pow(&V::int(2))?);
        }
        if z.magf() < TINY_MAG
            && let Some(phi) = lerch_series(&z, &s, &V::one())?
        {
            return Ok(&z * phi);
        }
        let absz = z.abs();
        let inside = absz.le(&V::f(0.75)) || (!s.isint() && absz.lt(&V::f(0.9)));
        let outside = absz.ge(&V::f(1.4));
        without_loss(|largest| {
            if inside {
                return polylog_series(&s, &z, largest);
            }
            if !s.isint() {
                return polylog_general(&s, &z, largest);
            }
            let n = s.re().to_i64()?;
            if outside {
                let sign = V::int(-1).pow(&(&s + 1))?;
                let series = polylog_series(&s, &V::int(1).div(&z)?, largest)?;
                return Ok(sign * series + polylog_continuation(n, &z, largest)?);
            }
            polylog_unitcircle(n, &z, largest)
        })
    })
}

fn atan_f(x: &Mpf, p: i64, r: Rnd) -> MpResult<Mpf> {
    Ok(mpf_atan(x, p, r))
}
fn atan_c(z: &Mpc, p: i64, r: Rnd) -> MpResult<Mpc> {
    mpc_atan(z, p, r)
}

/// `ctx.expm1(x)`.
fn expm1(x: &V) -> R<V> {
    let x = x.cv();
    wrapped(|| {
        if x.is_zero() {
            return Ok(V::zero());
        }
        if x.magf() < -(prec() as f64) {
            return Ok(&x + V::f(0.5) * x.pow(&V::int(2))?);
        }
        sum_accurately(|| Ok(vec![exp(&x)?, V::int(-1)]))
    })
}

/// `ctx.chop(x)` with the default tolerance `100*eps`.
fn chop(x: &V) -> V {
    let tol = 100 * V::eps();
    let x = x.cv();
    let absx = x.abs();
    if absx.lt(&tol) {
        return V::zero();
    }
    if let V::C((re, im)) = &x {
        let at = &absx * &tol;
        let part_tol = if at.gt(&tol) { at } else { tol };
        if V::R(im.clone()).abs().lt(&part_tol) {
            return V::R(re.clone());
        }
        if V::R(re.clone()).abs().lt(&part_tol) {
            return V::C((Mpf::zero(), im.clone()));
        }
    }
    x
}

fn qval(v: V) -> QVal {
    match v.cv() {
        V::R(x) => (x, None),
        V::C((a, b)) => (a, Some(b)),
        _ => unreachable!(),
    }
}

fn unq(v: QVal) -> V {
    match v {
        (x, None) => V::R(x),
        (a, Some(b)) => V::C((a, b)),
    }
}

/// `ctx.quad(f, [0, inf])` (tanh-sinh).
fn quad_0_inf<F: Fn(&V) -> R<V>>(f: F) -> R<V> {
    Ok(quad(f, &Mpf::zero(), &Mpf::inf())?.0)
}

/// `ctx.quad(f, [a, b], error=True)` (tanh-sinh): the integral and the
/// error estimate.
pub(super) fn quad<F: Fn(&V) -> R<V>>(f: F, a: &Mpf, b: &Mpf) -> R<(V, V)> {
    let p = prec();
    let mut g = |x: &Mpf, wp: i64| -> R<QVal> {
        go_on()?;
        // A few elementary functions at each node.
        bela_par::work::charge_with(|| 64 * (1 + (wp / 256).unsigned_abs() as usize));
        let _g = PrecGuard::new();
        set_prec(wp);
        f(&V::R(x.clone())).map(qval)
    };
    let (v, error) = quadts(&mut g, a, b, p)?;
    Ok((unq(v), V::R(error)))
}

/// `ctx.lerchphi(z, s, a)`.
pub(crate) fn lerchphi(z: &V, s: &V, a: &V) -> R<V> {
    let (z, s, a) = (z.cv(), s.cv(), a.cv());
    wrapped(|| lerchphi_inner(&z, &s, &a))
}

fn lerchphi_inner(z: &V, s: &V, a: &V) -> R<V> {
    if z.eqi(0) {
        return a.pow(&-s);
    }
    if z.eqi(1) {
        return zeta(s, a);
    }
    if a.eqi(1) {
        return polylog(s, z)?.div(z);
    }
    if a.re().lti(1) {
        if a.isnpint() {
            return value_err("Lerch transcendent complex infinity");
        }
        let c = (1 - a.re()).mpf().unwrap();
        let m = crate::mpf::to_int(&crate::mpf::mpf_ceil(&c, prec(), RND), None)?;
        let Some(m) = num_traits::ToPrimitive::to_i64(&m) else {
            return Err(Er::NotImpl);
        };
        if m > super::zeta::MAX_SHIFT {
            return Err(Er::NotImpl);
        }
        let mut v = V::zero();
        let mut zpow = V::one();
        for n in 0..m {
            v = &v + zpow.div(&(a + n).pow(s)?)?;
            zpow = &zpow * z;
        }
        return Ok(zpow * lerchphi(z, s, &(a + m))? + v);
    }
    // Below 1/2 the terms fall fast enough to be cheaper than an integration.
    if z.magf() < 0.0
        && let Some(phi) = lerch_series(z, s, a)?
    {
        return Ok(phi);
    }
    // The Gauss function is a few series or a transformation of it, and an
    // integration hundreds of values of several functions.
    if s.eqi(1) {
        let gauss = hyper(&[V::int(1), a.clone()], &[a + 1], z, &Kw::default())?;
        return gauss.div(a);
    }
    let g = ln(z)?;
    let t1 = V::int(1).div(&(2 * a.pow(s)?))?;
    let gi = gammainc_v(&(1 - s), Some(&(-a * &g)), None, false)?;
    let t2 = (gi * (-&g).pow(&(s - 1))?).div(&z.pow(a)?)?;
    let mut v = t1 + t2;
    let h = s.div(&V::int(2))?;
    let r = 2 * V::pi();
    let f = |t: &V| -> R<V> {
        // Far out the integrand is below exp(-pi*t) (times a power of
        // t): mpmath still evaluates it, with huge but finite
        // exponentials whose exponents overflow the i64 exponents used
        // here. It is far below the working precision, so it adds zero.
        if t.gt(&V::int(8 * prec())) {
            let zero = Mpf::zero();
            let c = z.is_complex() || s.is_complex() || a.is_complex() || z.lti(0);
            return Ok(if c {
                V::C((zero.clone(), zero))
            } else {
                V::R(zero)
            });
        }
        let num = sin(&(s * wrap(&t.div(a)?, atan_f, atan_c)? - t * &g))?;
        let den = (a.pow(&V::int(2))? + t.pow(&V::int(2))?).pow(&h)? * expm1(&(&r * t))?;
        num.div(&den)
    };
    v = &v + 2 * quad_0_inf(f)?;
    if z.im().is_zero() && s.im().is_zero() && a.im().is_zero() && z.re().lti(1) {
        v = chop(&v);
    }
    Ok(v)
}

type Cache = HashMap<i64, (i64, V)>;

fn stieltjes_cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The generalized Stieltjes constant for an `a` off the positive axis.
///
/// The integral of `stieltjes` keeps a real part only, which is right for
/// `a > 0` alone. Here it is the formula of Abel and Plana with both of its
/// terms, `i*(f(a + i*x) - f(a - i*x))` with `f(t) = log(t)**n/t`. It needs
/// `re(a) > 0`, which the recurrence `f(a) + stieltjes(n, a + 1)` reaches.
/// An order above 50 would need more digits than it works with.
fn stieltjes_plane(n: &V, a: &V) -> R<V> {
    const MAX_SHIFT: i64 = 1000;
    const MAX_ORDER: i64 = 50;
    if a.re().lti(-MAX_SHIFT) || n.gti(MAX_ORDER) {
        return Err(Er::NotImpl);
    }
    let g = PrecGuard::new();
    let sq = crate::mpf::to_float(&n.mpf().ok_or(Er::NotImpl)?, RND).sqrt() as i64;
    set_prec(g.orig() + 20 + 2 * sq);
    let f = |t: &V| -> R<V> { ln(t)?.pow(n)?.div(t) };
    let mut a = a.clone();
    let mut v = V::int(0);
    while a.re().lti(1) {
        v = v + f(&a)?;
        a = a + 1;
    }
    let s = quad_0_inf(|x: &V| {
        let ix = V::j() * x;
        (f(&(&a + &ix))? - f(&(&a - &ix))?).div(&expm1(&(2 * V::pi() * x))?)
    })?;
    let la = ln(&a)?;
    v = v + f(&a)?.div(&V::int(2))? - la.pow(&(n + 1))?.div(&(n + 1))? + V::j() * s;
    drop(g);
    Ok(v.pos())
}

/// `ctx.stieltjes(n, a)`. mpmath caches the values for `a = 1` (and
/// returns a cached value computed at a higher precision, rounded); the
/// cache is mirrored.
pub(crate) fn stieltjes(n: &V, a: &V) -> R<V> {
    let (n, a) = (n.cv(), a.cv());
    if n.lti(0) {
        return value_err("Stieltjes constants defined for n >= 0");
    }
    if n.is_complex() {
        return Err(Er::NotImpl);
    }
    if a.is_complex() || a.re().lti(0) {
        return stieltjes_plane(&n, &a);
    }
    let key = if n.isint() { n.to_i64().ok() } else { None };
    if a.eqi(1) {
        if n.eqi(0) {
            return Ok(V::euler());
        }
        if let Some(k) = key {
            let c = stieltjes_cache().lock().unwrap_or_else(|e| e.into_inner());
            if let Some((p, s)) = c.get(&k)
                && *p >= prec()
            {
                return Ok(s.pos());
            }
        }
    }
    let mag = std::cell::RefCell::new(V::int(1));
    let f = |x: &V| -> R<V> {
        let xa = x.div(&a)?;
        let l = ln(&(&a - V::j() * x))?.pow(&n)?;
        let d1 = 1 + xa.pow(&V::int(2))?;
        let d2 = exp(&(2 * V::pi() * x))? - 1;
        let v = ((&xa - V::j()) * l).div(&d1)?.div(&d2)?;
        v.re_().div(&mag.borrow())
    };
    let v = {
        let g = PrecGuard::new();
        let orig = g.orig();
        if n.gti(50) {
            set_prec(20);
            let m = quad_0_inf(f)?;
            *mag.borrow_mut() = m;
        }
        let nf = n.mpf().unwrap();
        let sq = crate::mpf::to_float(&nf, RND).sqrt() as i64;
        set_prec(orig + 10 + sq);
        let s = quad_0_inf(f)?;
        let la = ln(&a)?;
        let t1 = la.pow(&n)?.div(&(2 * &a))?;
        let t2 = la.pow(&(&n + 1))?.div(&(&n + 1))?;
        let t3 = (2 * s).div(&a)? * &*mag.borrow();
        t1 - t2 + t3
    };
    if a.eqi(1)
        && let Some(k) = key
    {
        stieltjes_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(k, (prec(), v.clone()));
    }
    Ok(v.pos())
}
