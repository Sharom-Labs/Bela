//! Gaussian integers and rationals, from
//! `sympy/polys/domains/gaussiandomains.py`: the elements of `ZZ_I` and
//! `QQ_I`, as `(x, y)` for `x + y*I`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use crate::domain::{q_add, q_div, q_mul};

/// A Gaussian integer `x + y*I`.
pub type GInt = (BigInt, BigInt);
/// A Gaussian rational.
pub type GRat = (BigRational, BigRational);

pub fn gi_mul(a: &GInt, b: &GInt) -> GInt {
    (&a.0 * &b.0 - &a.1 * &b.1, &a.0 * &b.1 + &a.1 * &b.0)
}

pub fn gi_sub(a: &GInt, b: &GInt) -> GInt {
    (&a.0 - &b.0, &a.1 - &b.1)
}

pub fn gi_is_zero(a: &GInt) -> bool {
    a.0.is_zero() && a.1.is_zero()
}

/// `GaussianInteger.__divmod__`: the quotient rounded to the nearest
/// Gaussian integer (halves up), and the remainder.
pub fn gi_divmod(a: &GInt, b: &GInt) -> (GInt, GInt) {
    let (x, y) = b;
    let p: BigInt = &a.0 * x + &a.1 * y;
    let q: BigInt = -(&a.0 * y) + &a.1 * x;
    let c: BigInt = x * x + y * y;
    let two_c: BigInt = 2 * &c;
    let px: BigInt = 2 * p + &c;
    let py: BigInt = 2 * q + &c;
    let qx = px.div_floor(&two_c);
    let qy = py.div_floor(&two_c);
    let quo = (qx, qy);
    let rem = gi_sub(a, &gi_mul(&quo, b));
    (quo, rem)
}

/// `quadrant()`: 0 to 3, by the signs of the parts.
pub fn gi_quadrant(a: &GInt) -> usize {
    let (x, y) = a;
    if y.is_positive() {
        if x.is_positive() { 0 } else { 1 }
    } else if y.is_negative() {
        if x.is_negative() { 2 } else { 3 }
    } else if !x.is_negative() {
        0
    } else {
        2
    }
}

/// `units[-quadrant]` with `units = (1, I, -1, -I)`.
pub fn gi_canonical_unit(a: &GInt) -> GInt {
    let one = BigInt::one();
    let zero = BigInt::zero();
    match gi_quadrant(a) {
        0 => (one, zero),
        1 => (zero, -one),
        2 => (-one, zero),
        _ => (zero, one),
    }
}

/// `GaussianIntegerRing.gcd`: Euclid, then normalized.
pub fn gi_gcd(a: &GInt, b: &GInt) -> GInt {
    let (mut a, mut b) = (a.clone(), b.clone());
    while !gi_is_zero(&b) {
        let r = gi_divmod(&a, &b).1;
        a = std::mem::replace(&mut b, r);
    }
    let u = gi_canonical_unit(&a);
    gi_mul(&a, &u)
}

/// `GaussianIntegerRing.gcdex`: `(s, t, h)` with `s*a + t*b = h`.
pub fn gi_gcdex(a: &GInt, b: &GInt) -> (GInt, GInt, GInt) {
    let one = (BigInt::one(), BigInt::zero());
    let zero = (BigInt::zero(), BigInt::zero());
    let (mut x_a, mut x_b) = (one.clone(), zero.clone());
    let (mut y_a, mut y_b) = (zero, one);
    let (mut a, mut b) = (a.clone(), b.clone());
    while !gi_is_zero(&b) {
        let q = gi_divmod(&a, &b).0;
        let nb = gi_sub(&a, &gi_mul(&q, &b));
        a = std::mem::replace(&mut b, nb);
        let nx = gi_sub(&x_a, &gi_mul(&q, &x_b));
        x_a = std::mem::replace(&mut x_b, nx);
        let ny = gi_sub(&y_a, &gi_mul(&q, &y_b));
        y_a = std::mem::replace(&mut y_b, ny);
    }
    let u = gi_canonical_unit(&a);
    (gi_mul(&x_a, &u), gi_mul(&y_a, &u), gi_mul(&a, &u))
}

/// `GaussianIntegerRing.lcm`: `a*b // gcd(a, b)`.
pub fn gi_lcm(a: &GInt, b: &GInt) -> GInt {
    gi_divmod(&gi_mul(a, b), &gi_gcd(a, b)).0
}

pub fn gr_mul(a: &GRat, b: &GRat) -> GRat {
    // Use the same cross-cancelling arithmetic and fast integer gcd as QQ.
    // Reducing full rational products here dominates exact GCDs over QQ_I
    // (and CC, which computes GCDs through QQ_I).
    (
        q_add(&q_mul(&a.0, &b.0), &q_mul(&a.1, &b.1), true),
        q_add(&q_mul(&a.0, &b.1), &q_mul(&a.1, &b.0), false),
    )
}

/// `GaussianRational.__truediv__` for `b != 0`.
pub fn gr_div(a: &GRat, b: &GRat) -> GRat {
    let (x, y) = b;
    let c = q_add(&q_mul(x, x), &q_mul(y, y), false);
    assert!(!c.is_zero(), "division by zero");
    (
        q_div(&q_add(&q_mul(&a.0, x), &q_mul(&a.1, y), false), &c),
        q_div(&q_add(&q_mul(&a.1, x), &q_mul(&a.0, y), true), &c),
    )
}

/// `QQ_I.denom(a)`: the lcm of the parts' denominators.
pub fn gr_denom(a: &GRat) -> BigInt {
    crate::intgcd::lcm(a.0.denom(), a.1.denom())
}

/// `QQ_I.numer(a)`: `a * denom(a)` as a Gaussian integer.
pub fn gr_numer(a: &GRat) -> GInt {
    let d = gr_denom(a);
    (
        a.0.numer() * (&d / a.0.denom()),
        a.1.numer() * (&d / a.1.denom()),
    )
}

#[cfg(test)]
#[path = "gauss/tests.rs"]
mod tests;
