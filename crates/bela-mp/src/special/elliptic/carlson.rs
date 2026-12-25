//! Carlson's symmetric elliptic integrals `R_F`, `R_C` and `R_J`
//! (`RF_calc`, `RC_calc`, `RJ_calc`, `elliprf`, `elliprj` of
//! `mpmath/functions/elliptic.py`), by duplication.
//!
//! Where Carlson's algorithm alone may pick the wrong branch, `R_J` starts
//! with a numerical integration around the singularities, as mpmath does.

use crate::mpf::mpf_ceil;

use super::super::ctx::{Er, PrecGuard, R, RND, add_prec, go_on, prec, value_err};
use super::super::elem::{power, sqrt};
use super::super::elem_extra::{acos, acosh, conj, isnormal, nint, root};
use super::super::polylog::quad;
use super::super::value::V;
use super::rough::{self, Rough};

/// Python's `max(a, b, ...)`: the first of the largest.
fn pymax(xs: &[V]) -> V {
    let mut m = xs[0].clone();
    for x in &xs[1..] {
        if x.gt(&m) {
            m = x.clone();
        }
    }
    m
}

/// `x.real` (`x.imag`) of an mpf or mpc.
fn real(x: &V) -> V {
    x.cv().re_()
}

fn imag(x: &V) -> V {
    x.cv().im_()
}

/// `RF_calc(ctx, x, y, z, r)`.
pub(super) fn rf_calc(x: &V, y: &V, z: &V, r: &V) -> R<V> {
    if y.eq(z) {
        return rc_calc(x, y, true);
    }
    if x.eq(z) {
        return rc_calc(y, x, true);
    }
    if x.eq(y) {
        return rc_calc(z, x, true);
    }
    if !(isnormal(x) && isnormal(y) && isnormal(z)) {
        if x.isnan() || y.isnan() || z.isnan() {
            return Ok(x * y * z);
        }
        if x.isinf() || y.isinf() || z.isinf() {
            return Ok(V::zero());
        }
    }
    let (mut xm, mut ym, mut zm) = (x.clone(), y.clone(), z.clone());
    let a0 = (x + y + z).div(&V::int(3))?;
    let mut am = a0.clone();
    let q = root(&(3 * r), -6)? * pymax(&[(&a0 - x).abs(), (&a0 - y).abs(), (&a0 - z).abs()]);
    let g = V::f(0.25);
    let mut pow4 = V::one();
    loop {
        let xs = sqrt(&xm)?;
        let ys = sqrt(&ym)?;
        let zs = sqrt(&zm)?;
        let lm = &xs * &ys + &xs * &zs + &ys * &zs;
        let am1 = (&am + &lm) * &g;
        xm = (&xm + &lm) * &g;
        ym = (&ym + &lm) * &g;
        zm = (&zm + &lm) * &g;
        if (&pow4 * &q).lt(&am.abs()) {
            break;
        }
        am = am1;
        pow4 = &pow4 * &g;
    }
    let t = pow4.div(&am)?;
    let xx = (&a0 - x) * &t;
    let yy = (&a0 - y) * &t;
    let zz = -&xx - &yy;
    let e2 = &xx * &yy - zz.pow(&V::int(2))?;
    let e3 = &xx * &yy * &zz;
    let poly = 9240 - 924 * &e2 + 385 * e2.pow(&V::int(2))? + 660 * &e3 - 630 * &e2 * &e3;
    (power(&am, &V::f(-0.5))? * poly).div(&V::int(9240))
}

/// `RC_calc(ctx, x, y, r, pv)` (`r` is unused).
pub(super) fn rc_calc(x: &V, y: &V, pv: bool) -> R<V> {
    if !(isnormal(x) && isnormal(y)) {
        if x.isinf() || y.isinf() {
            return V::int(1).div(&(x * y));
        }
        if y.eqi(0) {
            return Ok(V::inf());
        }
        if x.eqi(0) {
            return V::pi().div(&sqrt(y)?)?.div(&V::int(2));
        }
        return value_err("RC_calc");
    }
    if pv && y.im_().eqi(0) && y.re_().lti(0) {
        return Ok(sqrt(&x.div(&(x - y))?)? * rc_calc(&(x - y), &-y, true)?);
    }
    if x.eq(y) {
        return V::int(1).div(&sqrt(x)?);
    }
    let mag = |v: &V| v.mag().expect("nonzero");
    let extraprec = crate::mpf::precision(
        &(2 * (-mag(&(x - y)) + mag(x)).max(crate::exponent::Exponent::ZERO)),
    )?;
    let _g = PrecGuard::new();
    add_prec(extraprec);
    if x.is_real_type() && y.is_real_type() {
        let (x, y) = (x.re_(), y.re_());
        let a = sqrt(&x.div(&y)?)?;
        if x.lt(&y) {
            let b = sqrt(&(&y - &x))?;
            acos(&a)?.div(&b)
        } else {
            let b = sqrt(&(&x - &y))?;
            acosh(&a)?.div(&b)
        }
    } else {
        let sx = sqrt(x)?;
        let sy = sqrt(y)?;
        acos(&sx.div(&sy)?)?.div(&(sqrt(&(1 - x.div(y)?))? * sy))
    }
}

/// Whether `RJ_calc` with `integration=1` proceeds without the initial
/// integral.
fn rj_ok(x: &V, y: &V, z: &V, p: &V) -> R<bool> {
    if real(x).gei(0) && real(y).gei(0) && real(z).gei(0) && real(p).gti(0) {
        return Ok(true);
    }
    if x.eq(p) || y.eq(p) || z.eq(p) {
        return Ok(true);
    }
    if !imag(p).eqi(0) || real(p).gei(0) {
        let real_nonneg = |t: &V| imag(t).eqi(0) && real(t).gei(0);
        if real_nonneg(x) && conj(y)?.eq(z) {
            return Ok(true);
        }
        if real_nonneg(y) && conj(x)?.eq(z) {
            return Ok(true);
        }
        if real_nonneg(z) && conj(x)?.eq(y) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Where to start Carlson's algorithm for arguments that are not [`rj_ok`]:
/// past every singularity, on a line from 0 that has the same ones above it as
/// the real axis, and is as far as it can be from their directions.
fn rj_start(arguments: [&V; 4]) -> R<V> {
    let least = arguments
        .iter()
        .map(|t| real(t))
        .reduce(|a, b| if b.lt(&a) { b } else { a })
        .expect("four arguments");
    let least = (-least).mpf().expect("a real part");
    let past = V::R(mpf_ceil(&least, prec(), RND)) + 1;
    let widest = std::f64::consts::FRAC_PI_2;
    let (mut below, mut above) = (-widest, widest);
    for t in arguments.iter().filter(|t| !t.is_zero()) {
        // The singularity is at -t; one on the axis counts as below it.
        let size = t.abs();
        let part = |x: &V| -> R<f64> {
            Ok(x.div(&size)?
                .mpf()
                .map_or(0.0, |x| crate::mpf::to_float(&x, RND)))
        };
        let angle = part(&imag(t))?.abs().atan2(-part(&real(t))?);
        if imag(t).lti(0) {
            above = above.min(angle);
        } else {
            below = below.max(-angle);
        }
    }
    let slope = f64::midpoint(below, above)
        .clamp(-widest / 2.0, widest / 2.0)
        .tan();
    Ok(&past + V::f(slope) * &past * V::j())
}

/// How often an interval of the initial integration is divided.
const DEEPEST: usize = 16;

/// The part of `R_J` from 0 to `end`, along the straight line, for arguments
/// of which the largest is about 1. Then the value isn't much smaller, as the
/// quadrature needs, whose error is absolute.
fn rj_initial(x: &V, y: &V, z: &V, p: &V, end: &V) -> R<V> {
    // By the square root of the distance, since one argument may be 0.
    let f = |u: &V| {
        let t = u * u * end;
        let roots = sqrt(&(&t + x))? * sqrt(&(&t + y))? * sqrt(&(&t + z))?;
        (2 * u * end).div(&(roots * (&t + p)))
    };
    let point = |t: f64| V::f(t).mpf().expect("a real number");
    let mut total = V::zero();
    // The arguments can be of very different sizes: near 0 the scale is that
    // of the smallest.
    let size = end.magf();
    let mut first = 0.5;
    for t in [x, y, z, p] {
        if !t.is_zero() {
            first = f64::min(first, ((t.magf() - size) / 2.0).exp2());
        }
    }
    let first = first.max(f64::MIN_POSITIVE);
    // Parts of an interval on which the estimate of the error is large, since
    // a singularity is near.
    let mut open = vec![(0.0, first, 0), (first, 1.0, 0)];
    while let Some((a, b, depth)) = open.pop() {
        let (value, error) = quad(f, &point(a), &point(b))?;
        let size = pymax(&[value.abs(), V::one()]);
        if error.lt(&(size * V::eps() * (1 << 20))) {
            total = total + value;
        } else if depth < DEEPEST {
            let middle = if a > 0.0 && b > 4.0 * a {
                a.sqrt() * b.sqrt()
            } else {
                (a + b) / 2.0
            };
            open.push((a, middle, depth + 1));
            open.push((middle, b, depth + 1));
        } else {
            return Err(Er::NotImpl);
        }
    }
    Ok(V::f(1.5) * total)
}

/// `RJ_calc(ctx, x, y, z, p, r, integration=1)`.
fn rj_calc(x: &V, y: &V, z: &V, p: &V, r: &V) -> R<V> {
    if !(isnormal(x) && isnormal(y) && isnormal(z) && isnormal(p)) {
        if x.isnan() || y.isnan() || z.isnan() || p.isnan() {
            return Ok(x * y * z);
        }
        if x.isinf() || y.isinf() || z.isinf() || p.isinf() {
            return Ok(V::zero());
        }
    }
    if p.is_zero() {
        return Ok(V::inf());
    }
    if [x, y, z].iter().filter(|t| t.is_zero()).count() > 1 {
        return Ok(V::inf());
    }
    if rj_ok(x, y, z, p)? {
        return rj_duplication(x, y, z, p, r);
    }
    if let Some(value) = rj_other_branch(x, y, z, p)? {
        return Ok(value);
    }
    rj_by_path(x, y, z, p, r)
}

/// `R_J` for all arguments: the integral up to a point from which Carlson's
/// algorithm is right, and the rest by that algorithm.
fn rj_by_path(x: &V, y: &V, z: &V, p: &V, r: &V) -> R<V> {
    // `R_J` is homogeneous, of degree -3/2.
    let largest = [x, y, z, p]
        .iter()
        .map(|t| t.magf())
        .fold(f64::MIN, f64::max);
    let half = (largest / 2.0).ceil();
    let half = if half.abs() < 1e15 { half as i64 } else { 0 };
    let scale = V::int(2).pow(&V::int(-2 * half))?;
    let (x, y, z, p) = (&(x * &scale), &(y * &scale), &(z * &scale), &(p * &scale));
    let end = rj_start([x, y, z, p])?;
    let initial = rj_initial(x, y, z, p, &end)?;
    let rest = rj_duplication(&(x + &end), &(y + &end), &(z + &end), &(p + &end), r)?;
    Ok((initial + rest) * V::int(2).pow(&V::int(-3 * half))?)
}

/// The precision at which [`rj_other_branch`] integrates.
const BRANCH_BITS: i64 = 64;

/// `R_J` by Carlson's algorithm where that may be on another branch. Only the
/// logarithms in it can be, and the period of each is a multiple of
/// `3*pi/sqrt((p - x)*(p - y)*(p - z))`, the residue at the pole. So a value
/// with few digits tells how many of these are missing. `None` if it doesn't.
fn rj_other_branch(x: &V, y: &V, z: &V, p: &V) -> R<Option<V>> {
    let period = || -> R<V> {
        let delta = (p - x) * (p - y) * (p - z);
        (3 * V::pi().pos()).div(&sqrt(&delta)?)
    };
    // Machine numbers are enough for that nearly always.
    if let Some(rough) = rj_machine(x, y, z, p)? {
        let value = rj_duplication(x, y, z, p, &(V::eps() * 1024))?;
        let missing = (&rough - &value).div(&period()?)?;
        let count = nint(&missing.re())?;
        if (&missing - &count).abs().lt(&V::f(1e-6)) {
            if count.is_zero() {
                return Ok(Some(value));
            }
            return rj_moved(x, y, z, p, &count, &rough, &period).map(Some);
        }
    }
    let guard = PrecGuard::new();
    if guard.orig() <= 2 * BRANCH_BITS {
        return Ok(None);
    }
    add_prec(BRANCH_BITS - guard.orig());
    let r = V::eps() * 1024;
    let rough = rj_by_path(x, y, z, p, &r)?;
    let missing = (&rough - rj_duplication(x, y, z, p, &r)?).div(&period()?)?;
    let count = nint(&missing.re())?;
    if !(&missing - &count).abs().lt(&V::f(1e-6)) {
        return Ok(None);
    }
    drop(guard);
    rj_moved(x, y, z, p, &count, &rough, &period).map(Some)
}

/// Carlson's algorithm and `count` periods more, which is about `rough`.
fn rj_moved(x: &V, y: &V, z: &V, p: &V, count: &V, rough: &V, period: &impl Fn() -> R<V>) -> R<V> {
    // The bits that cancel between the two terms.
    let lost = match ((count * period()?).mag(), rough.mag()) {
        (Some(term), Some(value)) => crate::mpf::precision(&(term - value))?.max(0),
        _ => 0,
    };
    let _guard = PrecGuard::new();
    add_prec(lost);
    let value = rj_duplication(x, y, z, p, &(V::eps() * 1024))?;
    Ok(value + count * period()?)
}

/// `R_J` to some digits by [`rough::rj`], or `None` where the arguments are
/// too far from each other for machine numbers.
fn rj_machine(x: &V, y: &V, z: &V, p: &V) -> R<Option<V>> {
    let sizes = || {
        [x, y, z, p]
            .into_iter()
            .filter(|t| !t.is_zero())
            .map(V::magf)
    };
    let largest = sizes().fold(f64::MIN, f64::max);
    let least = sizes().fold(f64::MAX, f64::min);
    if !(largest.abs() < 1e6 && largest - least < 200.0) {
        return Ok(None);
    }
    // `R_J` is homogeneous, of degree -3/2.
    let half = (largest / 2.0).ceil() as i64;
    let scale = V::int(2).cv().pow(&V::int(-2 * half))?;
    let (x, y, z, p) = (&(x * &scale), &(y * &scale), &(z * &scale), &(p * &scale));
    let end = rj_start([x, y, z, p])?;
    let machine = |v: &V| -> Option<Rough> {
        let part = |v: V| Some(crate::mpf::to_float(&v.mpf()?, RND));
        let (re, im) = (part(real(v))?, part(imag(v))?);
        // The side of the cut must not be lost.
        (im != 0.0 || imag(v).is_zero()).then_some(Rough(re, im))
    };
    let arguments = (|| {
        Some((
            [machine(x)?, machine(y)?, machine(z)?, machine(p)?],
            machine(&end)?,
        ))
    })();
    let Some(Rough(re, im)) = arguments.and_then(|(four, end)| rough::rj(four, end)) else {
        return Ok(None);
    };
    let value = V::f(re) + V::f(im) * V::j();
    Ok(Some(value * V::int(2).cv().pow(&V::int(-3 * half))?))
}

/// Carlson's algorithm for `R_J`, for arguments where it is right.
fn rj_duplication(x: &V, y: &V, z: &V, p: &V, r: &V) -> R<V> {
    let (mut xm, mut ym, mut zm, mut pm) = (x.clone(), y.clone(), z.clone(), p.clone());
    let a0 = (x + y + z + 2 * p).div(&V::int(5))?;
    let mut am = a0.clone();
    let delta = (p - x) * (p - y) * (p - z);
    let devs = [
        (&a0 - x).abs(),
        (&a0 - y).abs(),
        (&a0 - z).abs(),
        (&a0 - p).abs(),
    ];
    let q = root(&(V::f(0.25) * r), -6)? * pymax(&devs);
    let g = V::f(0.25);
    let mut pow4 = V::one();
    let mut s = V::int(0);
    loop {
        bela_par::work::charge(64);
        go_on()?;
        let sx = sqrt(&xm)?;
        let sy = sqrt(&ym)?;
        let sz = sqrt(&zm)?;
        let sp = sqrt(&pm)?;
        let lm = &sx * &sy + &sx * &sz + &sy * &sz;
        let am1 = (&am + &lm) * &g;
        xm = (&xm + &lm) * &g;
        ym = (&ym + &lm) * &g;
        zm = (&zm + &lm) * &g;
        pm = (&pm + &lm) * &g;
        let dm = (&sp + &sx) * (&sp + &sy) * (&sp + &sz);
        let em = (&delta * pow4.pow(&V::int(3))?).div(&dm.pow(&V::int(2))?)?;
        if (&pow4 * &q).lt(&am.abs()) {
            break;
        }
        let t = (rc_calc(&V::one(), &(V::one() + &em), true)? * &pow4).div(&dm)?;
        s = &s + &t;
        pow4 = &pow4 * &g;
        am = am1;
    }
    let t = pow4.div(&am)?;
    let xx = (&a0 - x) * &t;
    let yy = (&a0 - y) * &t;
    let zz = (&a0 - z) * &t;
    let pp = (-&xx - &yy - &zz).div(&V::int(2))?;
    let p2 = pp.pow(&V::int(2))?;
    let p3 = pp.pow(&V::int(3))?;
    let e2 = &xx * &yy + &xx * &zz + &yy * &zz - 3 * &p2;
    let xyz = &xx * &yy * &zz;
    let e3 = &xyz + 2 * &e2 * &pp + 4 * &p3;
    let e4 = (2 * &xx * &yy * &zz + &e2 * &pp + 3 * &p3) * &pp;
    let e5 = &xyz * &p2;
    let poly = 24024 - 5148 * &e2 + 2457 * e2.pow(&V::int(2))? + 4004 * &e3
        - 4158 * &e2 * &e3
        - 3276 * &e4
        + 2772 * &e5;
    let v1 = (pow4 * power(&am, &V::f(-1.5))? * poly).div(&V::int(24024))?;
    let v2 = 6 * s;
    Ok(V::zero() + v1 + v2)
}

/// `tol = ctx.eps * 2**10` at `ctx.prec + 20`, and the guard restoring
/// the precision.
fn tol() -> (PrecGuard, V) {
    let g = PrecGuard::new();
    add_prec(20);
    (g, V::eps() * 1024)
}

/// `ctx.elliprf(x, y, z)`.
pub(crate) fn elliprf(x: &V, y: &V, z: &V) -> R<V> {
    let (g, r) = tol();
    let v = rf_calc(&x.cv(), &y.cv(), &z.cv(), &r)?;
    drop(g);
    Ok(v.pos())
}

/// `ctx.elliprj(x, y, z, p)`.
pub(crate) fn elliprj(x: &V, y: &V, z: &V, p: &V) -> R<V> {
    let (g, r) = tol();
    let v = rj_calc(&x.cv(), &y.cv(), &z.cv(), &p.cv(), &r)?;
    drop(g);
    Ok(v.pos())
}

/// `ctx.elliprd(x, y, z)`: `elliprj(x, y, z, z)`.
pub(crate) fn elliprd(x: &V, y: &V, z: &V) -> R<V> {
    elliprj(x, y, z, z)
}

#[cfg(test)]
#[path = "carlson_tests.rs"]
mod tests;
