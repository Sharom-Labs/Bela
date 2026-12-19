//! Fast gcd of big integers, and rationals reduced with it.
//!
//! `num-integer`'s gcd is Stein's binary algorithm, which shifts the whole
//! number once per step: for operands of a million bits it is several
//! times slower than CPython's `math.gcd` (Lehmer's algorithm), which
//! SymPy's `igcd` and `Rational` use.

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{One, Zero};

/// `gcd(a, b)` of nonnegative integers: Lehmer's algorithm, shared with
/// the polynomial domains.
pub(crate) fn gcd_biguint(a: &BigUint, b: &BigUint) -> BigUint {
    bela_polys_support::intgcd::gcd_uint(a, b)
}

/// `gcd(a, b)`, nonnegative.
pub(crate) fn gcd_bigint(a: &BigInt, b: &BigInt) -> BigInt {
    BigInt::from_biguint(Sign::Plus, gcd_biguint(a.magnitude(), b.magnitude()))
}

/// `num/den` in lowest terms with a positive denominator (`den != 0`).
pub(crate) fn reduce(num: BigInt, den: BigInt) -> (BigInt, BigInt) {
    let g = gcd_bigint(&num, &den);
    let (mut num, mut den) = if g.is_one() || g.is_zero() {
        (num, den)
    } else {
        (num / &g, den / &g)
    };
    if den.sign() == Sign::Minus {
        num = -num;
        den = -den;
    }
    (num, den)
}

/// `(a/b) + (c/d)` for reduced fractions with positive denominators, by
/// Henrici's algorithm (gcds of the denominators, not of the full sum):
/// the result is reduced.
pub(crate) fn add_reduced(a: &BigInt, b: &BigInt, c: &BigInt, d: &BigInt) -> (BigInt, BigInt) {
    let g = gcd_bigint(b, d);
    if g.is_one() {
        return (a * d + c * b, b * d);
    }
    let (q1, q2) = (b / &g, d / &g);
    let p = a * &q2 + c * &q1;
    if p.is_zero() {
        return (BigInt::zero(), BigInt::one());
    }
    let g2 = gcd_bigint(&p, &g);
    if g2.is_one() {
        return (p, q1 * q2 * g);
    }
    (p / &g2, q1 * q2 * (g / g2))
}

/// `(a/b) * (c/d)` for reduced fractions with positive denominators,
/// cancelling crosswise first: the result is reduced. This is SymPy's
/// `Rational.__mul__` (`Rational(a*c, b*d, igcd(a, d)*igcd(b, c))`), so
/// unreduced inputs give its result too (`0/4 * 2` is `0/2`).
pub(crate) fn mul_reduced(a: &BigInt, b: &BigInt, c: &BigInt, d: &BigInt) -> (BigInt, BigInt) {
    let g1 = gcd_bigint(a, d);
    let g2 = gcd_bigint(c, b);
    let div = |x: &BigInt, g: &BigInt| if g.is_one() { x.clone() } else { x / g };
    (div(a, &g1) * div(c, &g2), div(b, &g2) * div(d, &g1))
}

#[cfg(test)]
#[path = "gcd/tests.rs"]
mod tests;
