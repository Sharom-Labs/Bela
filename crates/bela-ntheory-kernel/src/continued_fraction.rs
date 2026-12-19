//! The integer core of `continued_fraction_periodic`: the continued
//! fraction of `(p + s*sqrt(d))/q`, with its period.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed as _, Zero as _};

use crate::NResult;

/// The terms of the rational `p/q`.
fn rational_terms(p: &BigInt, q: &BigInt) -> Vec<BigInt> {
    let (mut p, mut q) = (p.clone(), q.clone());
    if q.is_negative() {
        p = -p;
        q = -q;
    }
    let mut out = vec![];
    loop {
        let (a, r) = p.div_mod_floor(&q);
        out.push(a);
        if r.is_zero() {
            return out;
        }
        p = q;
        q = r;
    }
}

/// `floor((p + sgn*sqrt(d))/q)` for a non-square `d`.
fn floor_quad(p: &BigInt, sgn: i32, sd: &BigInt, q: &BigInt) -> BigInt {
    if q.is_negative() {
        return floor_quad(&-p, -sgn, sd, &-q);
    }
    // sd = isqrt(d); sqrt(d) is irrational.
    let num = if sgn >= 0 { p + sd } else { p - sd - 1 };
    num.div_floor(q)
}

/// `continued_fraction_periodic(p, q, d, s)`: `(terms, period)`; the
/// period is empty for a rational number.
pub fn continued_fraction_periodic(
    p: &BigInt,
    q: &BigInt,
    d: &BigInt,
    s: &BigInt,
) -> NResult<(Vec<BigInt>, Vec<BigInt>)> {
    if d.is_negative() {
        return Err(format!("expected non-negative for `d` but got {d}"));
    }
    if q.is_zero() {
        return Err("The denominator cannot be 0.".into());
    }
    let (mut p, mut q, mut s) = (p.clone(), q.clone(), s.clone());
    let mut d = if s.is_zero() {
        BigInt::zero()
    } else {
        d.clone()
    };
    let r = d.sqrt();
    if &r * &r == d {
        return Ok((rational_terms(&(&p + &s * r), &q), vec![]));
    }
    if q.is_negative() {
        p = -p;
        q = -q;
        s = -s;
    }
    let sgn = if s.is_negative() { -1 } else { 1 };
    // n = (p + s*sqrt(d))/q < 0: shift by w + 1 = floor(-n) + 1 and
    // subtract it from the first term.
    let d_s = &d * &s * &s;
    let isd = d_s.sqrt();
    let floor_n = floor_quad(&p, sgn, &isd, &q);
    if floor_n.is_negative() {
        let shift: BigInt = -&floor_n;
        let p2 = &p + &q * &shift;
        let (mut terms, mut period) = continued_fraction_periodic(&p2, &q, &d, &s)?;
        if terms.is_empty() {
            // A purely periodic tail: its first period term takes the
            // shift and the period rotates.
            let first = period.remove(0);
            period.push(first.clone());
            terms.push(first);
        }
        terms[0] -= shift;
        return Ok((terms, period));
    }
    d = d_s;
    if !(&d - &p * &p).mod_floor(&q).is_zero() {
        d *= &q * &q;
        p *= &q;
        q = &q * &q;
    }
    let isd = d.sqrt();
    let mut terms: Vec<BigInt> = vec![];
    let mut seen: Vec<(BigInt, BigInt)> = vec![];
    loop {
        if let Some(i) = seen.iter().position(|e| e.0 == p && e.1 == q) {
            let period = terms.split_off(i);
            return Ok((terms, period));
        }
        seen.push((p.clone(), q.clone()));
        let t = floor_quad(&p, sgn, &isd, &q);
        p = &t * &q - &p;
        q = (&d - &p * &p).div_floor(&q);
        terms.push(t);
    }
}
