//! Fast complex-root approximations, certified by an exact Rouché bound.
//!
//! Newton iteration is only a proposal. A disk strictly inside the existing
//! isolating rectangle must contain exactly one zero before we use its center.
//! No numerical convergence heuristic is trusted as a root certificate.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::mpc::{self as mc, Mpc};
use bela_mp::mpf::{self as mp, Mpf, Rnd};
use bela_polys_roots::ComplexInterval;
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};

use super::cache::Key;

mod dyadic;
use dyadic::Dyadic;

type C = (Q, Q);
type DC = (Dyadic, Dyadic);

fn mul(a: &DC, b: &DC) -> DC {
    (
        a.0.mul(&b.0).sub(&a.1.mul(&b.1)),
        a.0.mul(&b.1).add(&a.1.mul(&b.0)),
    )
}

fn rational(x: &Mpf) -> Option<Q> {
    if x.is_inf() || x.is_ninf() || x.is_nan() || x.exp.abs() > 16384 {
        return None;
    }
    let mut n = x.man.clone();
    if x.sign != 0 {
        n = -n;
    }
    Some(if x.exp.clone() >= 0 {
        Q::from_integer(n << x.exp.to_usize().expect("bounded Newton exponent"))
    } else {
        Q::new(
            n,
            BigInt::one() << (-&x.exp).to_usize().expect("bounded Newton exponent"),
        )
    })
}

/// Prove that `|z-center| < radius` contains exactly one zero of `f`.
/// On its boundary, the linear Taylor term dominates all the other terms:
/// |f(c)| + sum(k>=2, |Taylor_k| r^k) < |f'(c)| r.
/// L1 upper bounds and a max-component lower bound avoid irrational norms.
fn certified(f: &Key, center: &C, radius: &Q, rect: &ComplexInterval) -> bool {
    if &center.0 - radius <= rect.ax()
        || &center.0 + radius >= rect.bx()
        || &center.1 - radius <= rect.ay()
        || &center.1 + radius >= rect.by()
    {
        return false;
    }
    dominates_linear(f, center, radius)
}

/// Newton's finite binary proposals and radius are dyadic. Perform the
/// identical exact Taylor inequality without general rational GCDs. Retain
/// the general-rational calculation for any nondyadic proposals as well.
fn dominates_linear(f: &Key, center: &C, radius: &Q) -> bool {
    dyadic_dominates_linear(f, center, radius).unwrap_or_else(|| rational_bound(f, center, radius))
}

fn dyadic_dominates_linear(f: &Key, center: &C, radius: &Q) -> Option<bool> {
    let center = (
        Dyadic::from_rational(&center.0)?,
        Dyadic::from_rational(&center.1)?,
    );
    let radius = Dyadic::from_rational(radius)?;
    // Coefficients of f(center + w), in ascending order.
    let mut t = vec![(Dyadic::integer(f[0].clone()), Dyadic::zero())];
    for a in &f[1..] {
        t.push((Dyadic::zero(), Dyadic::zero()));
        for k in (1..t.len()).rev() {
            let v = mul(&center, &t[k]);
            t[k] = (v.0.add(&t[k - 1].0), v.1.add(&t[k - 1].1));
        }
        let v = mul(&center, &t[0]);
        t[0] = (v.0.add(&Dyadic::integer(a.clone())), v.1);
    }
    let linear = t[1].0.abs().max(t[1].1.abs()).mul(&radius);
    let mut rest = t[0].0.abs().add(&t[0].1.abs());
    let mut power = radius.mul(&radius);
    for a in &t[2..] {
        rest = rest.add(&a.0.abs().add(&a.1.abs()).mul(&power));
        if rest >= linear {
            return Some(false);
        }
        power = power.mul(&radius);
    }
    Some(rest < linear)
}

/// The root of `f` in `rect` and a radius around it in which it certainly lies.
/// Where Newton's iteration from the center of `rect` may leave it,
/// exact bisections bring the start closer to the root until it stays.
/// `None` if `enough` holds for a rectangle first.
pub(super) fn approximate_closer(
    f: &Key,
    rect: &ComplexInterval,
    prec: i64,
    enough: impl Fn(&ComplexInterval) -> bool,
) -> Option<(C, Q)> {
    if !in_reach(f, prec) {
        return None;
    }
    let mut closer = rect.clone();
    while !enough(&closer) {
        if let Some(found) = approximate(f, &closer, prec) {
            return Some(found);
        }
        if bela_par::work::stop() {
            return None;
        }
        closer = closer.inner_refine().ok()?;
    }
    None
}

/// Very high precision stays on the established path.
fn in_reach(f: &Key, prec: i64) -> bool {
    f.len() >= 2 && (8..=4096).contains(&prec)
}

/// The bits of a root beyond those asked for that the radius around it leaves:
/// so many that the disk hardly ever touches a line that bisects a rectangle
/// of the size asked for, where the sides would need an exact analysis.
const RADIUS: i64 = 24;
/// The same for the center. Further bits only make the certificate longer.
const CENTER: i64 = 32;

/// `x` to the nearest multiple of `2**-bits`.
fn rounded(x: &Q, bits: i64) -> Q {
    let unit = BigInt::one() << bits.unsigned_abs() as usize;
    if bits >= 0 {
        Q::new((x * &unit).round().to_integer(), unit)
    } else {
        Q::from_integer((x / &unit).round().to_integer() * unit)
    }
}

fn approximate(f: &Key, rect: &ComplexInterval, prec: i64) -> Option<(C, Q)> {
    if !in_reach(f, prec) {
        return None;
    }
    // An ill-conditioned polynomial needs more digits than its root, and
    // those of high degree often are.
    let wp = prec + CENTER + 16 + 2 * f.len() as i64;
    let (cx, cy) = rect.center();
    let convert = |q: &Q| mp::from_rational(q.numer(), q.denom(), wp, Rnd::Nearest).ok();
    let mut z = (convert(&cx)?, convert(&cy)?);
    let coeffs: Vec<Mpf> = f
        .iter()
        .map(|a| mp::from_int(a.clone(), wp, Rnd::Nearest))
        .collect();
    for iteration in 1..=32 {
        let mut p = (coeffs[0].clone(), Mpf::zero());
        let mut d = mc::mpc_zero();
        for a in &coeffs[1..] {
            d = mc::mpc_add(&mc::mpc_mul(&d, &z, wp, Rnd::Nearest), &p, wp, Rnd::Nearest);
            p = mc::mpc_add_mpf(&mc::mpc_mul(&p, &z, wp, Rnd::Nearest), a, wp, Rnd::Nearest);
        }
        let delta: Mpc = mc::mpc_div(&p, &d, wp, Rnd::Nearest).ok()?;
        z = mc::mpc_sub(&z, &delta, wp, Rnd::Nearest);
        if iteration % 8 == 0 {
            let center = (rational(&z.0)?, rational(&z.1)?);
            // Bound each component's relative error.
            let size = center.0.abs().min(center.1.abs());
            if size.is_zero() {
                return None;
            }
            let bits = size.denom().bits() as i64 - size.numer().bits() as i64;
            let center = (
                rounded(&center.0, bits + prec + CENTER),
                rounded(&center.1, bits + prec + CENTER),
            );
            let radius = size / Q::from_integer(BigInt::one() << (prec + RADIUS) as usize);
            if certified(f, &center, &radius, rect) {
                return Some((center, radius));
            }
        }
    }
    None
}

// Original general-rational Taylor inequality: independent of Dyadic.
fn rational_bound(f: &Key, center: &C, radius: &Q) -> bool {
    fn mul(a: &C, b: &C) -> C {
        (&a.0 * &b.0 - &a.1 * &b.1, &a.0 * &b.1 + &a.1 * &b.0)
    }
    let mut t = vec![(Q::from_integer(f[0].clone()), Q::zero())];
    for a in &f[1..] {
        t.push((Q::zero(), Q::zero()));
        for k in (1..t.len()).rev() {
            let v = mul(center, &t[k]);
            t[k] = (v.0 + &t[k - 1].0, v.1 + &t[k - 1].1);
        }
        let v = mul(center, &t[0]);
        t[0] = (v.0 + Q::from_integer(a.clone()), v.1);
    }
    let linear = t[1].0.abs().max(t[1].1.abs()) * radius;
    let mut rest = t[0].0.abs() + t[0].1.abs();
    let mut power = radius * radius;
    for a in &t[2..] {
        rest += (a.0.abs() + a.1.abs()) * &power;
        if rest >= linear {
            return false;
        }
        power *= radius;
    }
    rest < linear
}

#[cfg(test)]
#[path = "newton/certificate_tests.rs"]
mod certificate_tests;
