//! `ctx.besseljzero(v, m)` (`bessel_zero(ctx, 1, 0, v, m)` of
//! `mpmath/functions/bessel.py`): McMahon's asymptotic estimate, root
//! isolation by sampling, and the Illinois solver of `ctx.findroot`.
//!
//! Like mpmath, isolating intervals found by bisection are cached (per
//! thread here, per process in mpmath) and reused by later calls.

use std::cell::RefCell;
use std::collections::HashMap;

use super::super::ctx::{PrecGuard, R, add_prec, prec, set_prec, value_err};
use super::super::elem::sign;
use super::super::value::V;
use super::besselj;
use crate::int::Int;

type Key = (u8, Int, crate::exponent::Exponent, i64);

thread_local! {
    static INTERVALS: RefCell<HashMap<Key, (V, V)>> = RefCell::new(HashMap::new());
}

fn key(v: &V, m: i64) -> Key {
    let x = v.mpf().expect("real");
    (x.sign, x.man.clone(), x.exp.clone(), m)
}

/// `mcmahon(ctx, 1, 0, v, m)`: the estimate and its error, `abs(s5)`.
fn mcmahon(v: &V, m: i64) -> R<(V, V)> {
    let u = 4 * v.pow(&V::int(2))?;
    let b = ((4 * m + 2 * v - 1) * V::pi()).div(&V::int(4))?;
    let b8 = 8 * &b;
    let um1 = &u - 1;
    let u2 = u.pow(&V::int(2))?;
    let u3 = u.pow(&V::int(3))?;
    let s1 = b.clone();
    let s2 = (-&um1).div(&b8)?;
    let s3 = (-4 * &um1 * (7 * &u - 31)).div(&(3 * b8.pow(&V::int(3))?))?;
    let s4 = (-32 * &um1 * (83 * &u2 - 982 * &u + 3779)).div(&(15 * b8.pow(&V::int(5))?))?;
    let p5 = 6949 * &u3 - 153855 * &u2 + 1585743 * &u - 6277237;
    let s5 = (-64 * &um1 * p5).div(&(105 * b8.pow(&V::int(7))?))?;
    let terms = [s1, s2, s3, s4, s5];
    let mut s = terms[0].clone();
    for i in 1..terms.len() {
        if terms[i].abs().lt(&terms[i - 1].abs()) {
            s = &s + &terms[i];
        }
    }
    // The loop's `err` is always overwritten by `abs(terms[-1])`.
    Ok((s, terms[4].abs()))
}

/// `ctx.linspace(a, b, n)`.
fn linspace(a: &V, b: &V, n: i64) -> R<Vec<V>> {
    let (a, b) = (a.cv().pos(), b.cv().pos());
    if n == 1 {
        return Ok(vec![a]);
    }
    let step = (&b - &a).div(&V::int(n - 1).cv())?;
    let mut y: Vec<V> = (0..n).map(|i| i * &step + &a).collect();
    *y.last_mut().unwrap() = b;
    Ok(y)
}

/// `generalized_bisection(ctx, f, a, b, n)`.
fn generalized_bisection(f: &dyn Fn(&V) -> R<V>, a: &V, b: &V, n: i64) -> R<Vec<(V, V)>> {
    let mut big_n = n + 1;
    loop {
        let points = linspace(a, b, big_n)?;
        let signs = points.iter().map(|x| sign(&f(x)?)).collect::<R<Vec<_>>>()?;
        let ok: Vec<(V, V)> = (0..points.len() - 1)
            .filter(|&i| (&signs[i] * &signs[i + 1]).eqi(-1))
            .map(|i| (points[i].clone(), points[i + 1].clone()))
            .collect();
        if ok.len() as i64 == n {
            return Ok(ok);
        }
        big_n *= 2;
    }
}

/// `ctx.findroot(f, (a, b), solver='illinois', verify=False)`.
fn find_in_interval(f: &dyn Fn(&V) -> R<V>, ab: &(V, V)) -> R<V> {
    let _g = PrecGuard::new();
    add_prec(20);
    let tol = V::eps() * 1024;
    let (mut a, mut b) = (ab.0.cv(), ab.1.cv());
    if f(&a)?.abs().eqi(0) {
        return Ok(a);
    }
    let maxsteps = 30;
    let mut fa = f(&a)?;
    let mut fb = f(&b)?;
    let mut i = 0;
    let mut x = None;
    loop {
        let l = &b - &a;
        if l.is_zero() {
            break;
        }
        let s = (&fb - &fa).div(&l)?;
        let z = &a - fa.div(&s)?;
        let fz = f(&z)?;
        let (xi, err, last) = if fz.abs().lt(&tol) {
            (z, l, true)
        } else {
            if (&fz * &fb).lti(0) {
                a = b;
                fa = fb;
            } else {
                fa = V::f(0.5) * fa;
            }
            b = z;
            fb = fz;
            ((&a + &b).div(&V::int(2))?, l.abs(), false)
        };
        i += 1;
        let ax = xi.abs();
        let m = if V::int(1).lt(&ax) { ax } else { V::int(1) };
        let done = err.lt(&(&tol * &m)) || i >= maxsteps;
        x = Some(xi);
        if done || last {
            break;
        }
    }
    match x {
        Some(x) => Ok(x),
        None => value_err("Could not find root using the given solver."),
    }
}

/// `bessel_zero(ctx, 1, 0, v, m)`.
fn bessel_zero(v: &V, m: u64) -> R<V> {
    let _g = PrecGuard::new();
    let mag = |x: &V| x.mag().unwrap_or(crate::exponent::Exponent::from(i64::MIN));
    let mi = Int::from(m);
    let workprec = crate::mpf::precision(
        &crate::exponent::Exponent::from(prec())
            .max(mag(v))
            .max(mag(&V::Z(mi))),
    )? + 10;
    set_prec(workprec);
    let v = v.cv().pos();
    let m = m as i64;
    if v.lti(0) {
        return value_err("v cannot be negative");
    }
    if m < 1 {
        return value_err("m cannot be less than 1");
    }
    let f = |x: &V| besselj(&v, x);
    if let Some(ab) = INTERVALS.with(|c| c.borrow().get(&key(&v, m)).cloned()) {
        return find_in_interval(&f, &ab);
    }
    let isoltol = V::f(0.01);
    let (r, err) = mcmahon(&v, m)?;
    if err.lt(&isoltol) {
        return find_in_interval(&f, &(&r - &isoltol, &r + &isoltol));
    }
    let low = V::f(2.4);
    let mut n = m + 1;
    loop {
        let (r1, err) = mcmahon(&v, n)?;
        if err.lt(&isoltol) {
            let (r2, _) = mcmahon(&v, n + 1)?;
            let hi = V::f(0.5) * (r1 + r2);
            let intervals = generalized_bisection(&f, &low, &hi, n)?;
            INTERVALS.with(|c| {
                let mut c = c.borrow_mut();
                for (k, ab) in intervals.iter().enumerate() {
                    c.insert(key(&v, k as i64 + 1), ab.clone());
                }
            });
            return find_in_interval(&f, &intervals[(m - 1) as usize]);
        }
        n *= 2;
    }
}

/// `ctx.besseljzero(v, m)`.
pub(crate) fn besseljzero(v: &V, m: u64) -> R<V> {
    Ok(bessel_zero(v, m)?.pos())
}
