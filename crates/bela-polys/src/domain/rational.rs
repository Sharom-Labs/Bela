//! Canonical rational arithmetic, shared by QQ and Gaussian rationals.

use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use crate::intgcd::gcd as igcd;

// -- rational arithmetic, as SymPy's `PythonMPQ` ----------------------------------
//
// Henrici's algorithms take gcds of the smaller cross terms instead of
// reducing the full products, which is what makes `QQ` arithmetic fast.

/// `a + b`, or `a - b` when `sub` is set.
pub fn q_add(a: &BigRational, b: &BigRational, sub: bool) -> BigRational {
    if b.is_zero() {
        return a.clone();
    }
    if a.is_zero() {
        return if sub { -b } else { b.clone() };
    }
    let (ap, aq, bq) = (a.numer(), a.denom(), b.denom());
    let bp = if sub { -b.numer() } else { b.numer().clone() };
    if aq == bq {
        let p = ap + bp;
        if p.is_zero() {
            return BigRational::zero();
        }
        if aq.is_one() {
            return BigRational::from_integer(p);
        }
        let g = igcd(&p, aq);
        return if g.is_one() {
            BigRational::new_raw(p, aq.clone())
        } else {
            BigRational::new_raw(p / &g, aq / g)
        };
    }
    let g = igcd(aq, bq);
    if g.is_one() {
        return BigRational::new_raw(ap * bq + aq * &bp, bq * aq);
    }
    let (q1, q2) = (aq / &g, bq / &g);
    let p = ap * &q2 + bp * &q1;
    let g2 = igcd(&p, &g);
    if g2.is_one() {
        return BigRational::new_raw(p, q1 * q2 * g);
    }
    BigRational::new_raw(p / &g2, q1 * q2 * (g / g2))
}

/// `a * b`.
pub fn q_mul(a: &BigRational, b: &BigRational) -> BigRational {
    if a.is_zero() || b.is_zero() {
        return BigRational::zero();
    }
    let (ap, aq, bp, bq) = (a.numer(), a.denom(), b.numer(), b.denom());
    if aq.is_one() && ap.magnitude().is_one() {
        return if ap.is_negative() { -b } else { b.clone() };
    }
    if bq.is_one() && bp.magnitude().is_one() {
        return if bp.is_negative() { -a } else { a.clone() };
    }
    if aq.is_one() && bq.is_one() {
        return BigRational::from_integer(ap * bp);
    }
    let x1 = igcd(ap, bq);
    let x2 = igcd(bp, aq);
    if x1.is_one() && x2.is_one() {
        return BigRational::new_raw(ap * bp, aq * bq);
    }
    BigRational::new_raw((ap / &x1) * (bp / &x2), (aq / &x2) * (bq / &x1))
}

/// `a / b` for `b != 0`.
pub fn q_div(a: &BigRational, b: &BigRational) -> BigRational {
    if b.denom().is_one() && b.numer().magnitude().is_one() {
        return if b.is_negative() { -a } else { a.clone() };
    }
    if a.is_zero() && !b.is_zero() {
        return BigRational::zero();
    }
    let (ap, aq, bp, bq) = (a.numer(), a.denom(), b.numer(), b.denom());
    let x1 = igcd(ap, bp);
    let x2 = igcd(bq, aq);
    let (p, q) = ((ap / &x1) * (bq / &x2), (aq / &x2) * (bp / &x1));
    if q.is_negative() {
        BigRational::new_raw(-p, -q)
    } else {
        BigRational::new_raw(p, q)
    }
}

#[cfg(test)]
#[path = "rational/tests.rs"]
mod tests;
